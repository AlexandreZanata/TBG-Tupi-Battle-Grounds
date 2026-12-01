//! Independent Gateway router: session/IP rate limits, `owner_generation` routing, and UDS framing (`BE020`).

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, OwnerGeneration, SessionGeneration, TimestampMs};
use crate::observability::AtomicCounter;
use crate::protocol::{DOMAIN_PROTOCOL_VERSION, MAX_DOMAIN_FRAME_BYTES};
use crate::rolling_deploy::WorkerSlot;

/// Active route entry mapping a region to its authoritative worker slot and fencing generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionRoute {
    pub slot: WorkerSlot,
    pub owner_generation: OwnerGeneration,
    pub handoff_buffering: bool,
}

/// Framed message exchanged between Gateway and World Worker over local Unix Domain Sockets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UdsWorkerFrame {
    pub region_id: String,
    pub owner_generation: OwnerGeneration,
    pub account_id: AccountId,
    pub session_generation: SessionGeneration,
    pub payload: Vec<u8>,
}

/// Frames held for one region during a handoff, in arrival order.
#[derive(Debug, Clone)]
struct HandoffBuffer {
    /// Gateway time of the first frame held in this buffering episode.
    started_at_ms: TimestampMs,
    frames: VecDeque<UdsWorkerFrame>,
}

impl HandoffBuffer {
    fn frames_for(&self, account_id: AccountId) -> usize {
        self.frames
            .iter()
            .filter(|f| f.account_id == account_id)
            .count()
    }
}

/// Independent Gateway connection/routing state holding ZERO game-outcome authority.
#[derive(Debug, Clone)]
pub struct GatewayRouter {
    routes: BTreeMap<String, RegionRoute>,
    /// Bounded per-region command buffer during brief (< 250 ms) rolling handoffs.
    buffered_commands: BTreeMap<String, HandoffBuffer>,
    /// Per-IP rate window `(window_start_ms, count)`.
    ip_rate: BTreeMap<String, (TimestampMs, u32)>,
    /// Latest gateway time seen on any frame; ages buffers when a route changes (no clock there).
    clock_ms: TimestampMs,
    last_ip_prune_ms: TimestampMs,
    pub max_buffered_per_region: usize,
    /// Share of a region's handoff buffer one account may hold, so one client cannot starve the rest.
    pub max_buffered_per_client: usize,
    /// A buffering episode older than this is stalled (dead controller): its frames are dropped
    /// and new frames are rejected until the controller updates the route again.
    pub max_handoff_buffer_ms: u64,
    pub max_cmds_per_ip_window: u32,
    pub ip_window_ms: u64,
    /// Upper bound on concurrently tracked IP windows; new addresses fail closed past it.
    pub max_tracked_ips: usize,
    fencing_rejections: AtomicCounter,
}

impl Default for GatewayRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl GatewayRouter {
    pub fn new() -> Self {
        Self {
            routes: BTreeMap::new(),
            buffered_commands: BTreeMap::new(),
            ip_rate: BTreeMap::new(),
            clock_ms: 0,
            last_ip_prune_ms: 0,
            max_buffered_per_region: 256,
            max_buffered_per_client: 8,
            max_handoff_buffer_ms: 1_000,
            max_cmds_per_ip_window: 120,
            ip_window_ms: 1_000,
            max_tracked_ips: 16_384,
            fencing_rejections: AtomicCounter::default(),
        }
    }

    pub fn fencing_rejections_total(&self) -> u64 {
        self.fencing_rejections.get()
    }

    /// Updates a region route. `owner_generation` never regresses and one generation names exactly
    /// one slot. Turning handoff buffering off atomically returns the held frames, in arrival order,
    /// relabeled with the new slot and generation: the caller must forward them before any frame
    /// routed afterwards, which is what keeps per-region command order across a handoff.
    pub fn update_route(
        &mut self,
        region_id: impl Into<String>,
        slot: WorkerSlot,
        owner_generation: OwnerGeneration,
        handoff_buffering: bool,
    ) -> BackendResult<Vec<(WorkerSlot, UdsWorkerFrame)>> {
        let rid = region_id.into();
        if let Some(existing) = self.routes.get(&rid)
            && let Err(err) = check_route_transition(existing, slot, owner_generation)
        {
            if matches!(err, BackendError::StaleOwnerGeneration { .. }) {
                self.fencing_rejections.inc();
            }
            return Err(err);
        }
        let route = RegionRoute {
            slot,
            owner_generation,
            handoff_buffering,
        };
        self.routes.insert(rid.clone(), route);
        if handoff_buffering {
            self.drop_stalled_buffer(&rid);
            return Ok(Vec::new());
        }
        Ok(self.release_buffer(&rid, route))
    }

    /// Validates protocol version, IP rate limit, and routes or briefly buffers a client frame.
    pub fn route_client_frame(
        &mut self,
        client_ip: &str,
        protocol_version: u16,
        region_id: &str,
        account_id: AccountId,
        session_generation: SessionGeneration,
        payload: Vec<u8>,
        now_ms: TimestampMs,
    ) -> BackendResult<Option<(WorkerSlot, UdsWorkerFrame)>> {
        if protocol_version != DOMAIN_PROTOCOL_VERSION {
            return Err(BackendError::Protocol(format!(
                "gateway rejected protocol version {protocol_version}"
            )));
        }
        if payload.len() > MAX_DOMAIN_FRAME_BYTES {
            return Err(BackendError::Protocol(
                "gateway frame limit exceeded".into(),
            ));
        }
        self.clock_ms = self.clock_ms.max(now_ms);
        self.check_ip_rate(client_ip, now_ms)?;

        let route = *self
            .routes
            .get(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("no gateway route for {region_id}")))?;
        let frame = UdsWorkerFrame {
            region_id: region_id.to_string(),
            owner_generation: route.owner_generation,
            account_id,
            session_generation,
            payload,
        };
        if route.handoff_buffering {
            self.buffer_frame(frame, now_ms)?;
            return Ok(None);
        }
        Ok(Some((route.slot, frame)))
    }

    /// Releases frames still held for a region whose handoff buffering is already off. Frames are
    /// normally released by the `update_route` call that ends buffering, so this is usually empty;
    /// it refuses while buffering is on because the route still names the old owner.
    pub fn flush_handoff_buffer(
        &mut self,
        region_id: &str,
    ) -> BackendResult<Vec<(WorkerSlot, UdsWorkerFrame)>> {
        let route = *self
            .routes
            .get(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("route missing for {region_id}")))?;
        if route.handoff_buffering {
            return Err(BackendError::InvalidState(format!(
                "region {region_id} is still buffering for a handoff; end it with update_route"
            )));
        }
        Ok(self.release_buffer(region_id, route))
    }

    /// Validates an outbound worker reply against the Gateway's active `owner_generation` (fences stale slots!).
    pub fn accept_worker_reply(
        &self,
        region_id: &str,
        worker_slot: WorkerSlot,
        reply_generation: OwnerGeneration,
    ) -> BackendResult<()> {
        let route = self
            .routes
            .get(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("route missing for {region_id}")))?;
        if route.slot != worker_slot || route.owner_generation != reply_generation {
            self.fencing_rejections.inc();
            return Err(BackendError::StaleOwnerGeneration {
                expected: route.owner_generation,
                provided: reply_generation,
            });
        }
        Ok(())
    }

    pub fn route(&self, region_id: &str) -> Option<RegionRoute> {
        self.routes.get(region_id).copied()
    }

    /// Number of frames currently held for a region's handoff.
    pub fn buffered_len(&self, region_id: &str) -> usize {
        self.buffered_commands
            .get(region_id)
            .map_or(0, |b| b.frames.len())
    }

    /// Number of client addresses with a tracked rate window.
    pub fn tracked_ip_count(&self) -> usize {
        self.ip_rate.len()
    }

    fn buffer_frame(&mut self, frame: UdsWorkerFrame, now_ms: TimestampMs) -> BackendResult<()> {
        let max_age = self.max_handoff_buffer_ms;
        let buffer = self
            .buffered_commands
            .entry(frame.region_id.clone())
            .or_insert_with(|| HandoffBuffer {
                started_at_ms: now_ms,
                frames: VecDeque::new(),
            });
        if now_ms.saturating_sub(buffer.started_at_ms) >= max_age {
            // Handoff blew its budget: late frames are worthless and must not pile up.
            buffer.frames.clear();
            return Err(BackendError::RateLimited(
                "region handoff stalled; retry shortly".into(),
            ));
        }
        if buffer.frames.len() >= self.max_buffered_per_region {
            return Err(BackendError::RateLimited(
                "region handoff buffer full; retry shortly".into(),
            ));
        }
        if buffer.frames_for(frame.account_id) >= self.max_buffered_per_client {
            return Err(BackendError::RateLimited(
                "client handoff buffer share full; retry shortly".into(),
            ));
        }
        buffer.frames.push_back(frame);
        Ok(())
    }

    /// A controller that updates a route has recovered: a stalled episode restarts from empty.
    fn drop_stalled_buffer(&mut self, region_id: &str) {
        if self
            .buffered_commands
            .get(region_id)
            .is_some_and(|b| self.is_stalled(b))
        {
            self.buffered_commands.remove(region_id);
        }
    }

    fn is_stalled(&self, buffer: &HandoffBuffer) -> bool {
        self.clock_ms.saturating_sub(buffer.started_at_ms) >= self.max_handoff_buffer_ms
    }

    /// Removes a region's handoff buffer and relabels its frames for `route`, dropping a stalled episode.
    fn release_buffer(
        &mut self,
        region_id: &str,
        route: RegionRoute,
    ) -> Vec<(WorkerSlot, UdsWorkerFrame)> {
        let Some(buffer) = self.buffered_commands.remove(region_id) else {
            return Vec::new();
        };
        if self.is_stalled(&buffer) {
            return Vec::new();
        }
        buffer
            .frames
            .into_iter()
            .map(|mut frame| {
                frame.owner_generation = route.owner_generation;
                (route.slot, frame)
            })
            .collect()
    }

    fn check_ip_rate(&mut self, client_ip: &str, now_ms: TimestampMs) -> BackendResult<()> {
        self.prune_ip_windows(now_ms);
        if let Some(entry) = self.ip_rate.get_mut(client_ip) {
            if now_ms.saturating_sub(entry.0) >= self.ip_window_ms {
                *entry = (now_ms, 1);
                return Ok(());
            }
            if entry.1 >= self.max_cmds_per_ip_window {
                return Err(BackendError::RateLimited(
                    "gateway IP rate limit exceeded".into(),
                ));
            }
            entry.1 += 1;
            return Ok(());
        }
        if self.ip_rate.len() >= self.max_tracked_ips {
            return Err(BackendError::RateLimited(
                "gateway client address table full; retry shortly".into(),
            ));
        }
        self.ip_rate.insert(client_ip.to_string(), (now_ms, 1));
        Ok(())
    }

    /// Drops expired IP windows at most once per window, keeping the sweep amortized O(1) per frame.
    fn prune_ip_windows(&mut self, now_ms: TimestampMs) {
        if now_ms.saturating_sub(self.last_ip_prune_ms) < self.ip_window_ms {
            return;
        }
        let window = self.ip_window_ms;
        self.ip_rate
            .retain(|_, (start, _)| now_ms.saturating_sub(*start) < window);
        self.last_ip_prune_ms = now_ms;
    }
}

/// Rejects a generation regression and a generation reused for a different slot.
fn check_route_transition(
    existing: &RegionRoute,
    slot: WorkerSlot,
    owner_generation: OwnerGeneration,
) -> BackendResult<()> {
    if owner_generation < existing.owner_generation {
        return Err(BackendError::StaleOwnerGeneration {
            expected: existing.owner_generation,
            provided: owner_generation,
        });
    }
    if owner_generation == existing.owner_generation && slot != existing.slot {
        return Err(BackendError::StaleOwnerGeneration {
            expected: existing.owner_generation + 1,
            provided: owner_generation,
        });
    }
    Ok(())
}

/// Length-prefixed binary encoding for local Gateway <-> Worker Unix Domain Socket frames.
pub fn encode_uds_frame(frame: &UdsWorkerFrame) -> BackendResult<Vec<u8>> {
    let body = postcard::to_allocvec(frame)
        .map_err(|e| BackendError::Protocol(format!("encode uds frame: {e}")))?;
    if body.len() > MAX_DOMAIN_FRAME_BYTES + 256 {
        return Err(BackendError::Protocol("uds frame exceeds ceiling".into()));
    }
    let mut out = Vec::with_capacity(4 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Decodes a length-prefixed UDS worker frame cleanly.
pub fn decode_uds_frame(bytes: &[u8]) -> BackendResult<UdsWorkerFrame> {
    if bytes.len() < 4 {
        return Err(BackendError::Protocol("truncated uds frame header".into()));
    }
    let len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if len == 0 || bytes.len() != 4 + len || len > MAX_DOMAIN_FRAME_BYTES + 256 {
        return Err(BackendError::Protocol("invalid uds frame length".into()));
    }
    let (frame, rest): (UdsWorkerFrame, &[u8]) = postcard::take_from_bytes(&bytes[4..])
        .map_err(|e| BackendError::Protocol(format!("decode uds frame: {e}")))?;
    if !rest.is_empty() {
        return Err(BackendError::Protocol("trailing bytes in uds frame".into()));
    }
    Ok(frame)
}
