//! Independent Gateway router: session/IP rate limits, `owner_generation` routing, and UDS framing (`BE020`).

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, OwnerGeneration, SessionGeneration, TimestampMs};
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

/// Independent Gateway connection/routing state holding ZERO game-outcome authority.
#[derive(Debug, Default, Clone)]
pub struct GatewayRouter {
    routes: BTreeMap<String, RegionRoute>,
    /// Bounded per-region command buffer during brief (< 250 ms) rolling handoffs.
    buffered_commands: BTreeMap<String, VecDeque<UdsWorkerFrame>>,
    /// Per-IP rate window `(window_start_ms, count)`.
    ip_rate: BTreeMap<String, (TimestampMs, u32)>,
    pub max_buffered_per_region: usize,
    pub max_cmds_per_ip_window: u32,
    pub ip_window_ms: u64,
}

impl GatewayRouter {
    pub fn new() -> Self {
        Self {
            routes: BTreeMap::new(),
            buffered_commands: BTreeMap::new(),
            ip_rate: BTreeMap::new(),
            max_buffered_per_region: 256,
            max_cmds_per_ip_window: 120,
            ip_window_ms: 1_000,
        }
    }

    /// Updates a region route, enforcing strictly monotonic `owner_generation` (never regresses!).
    pub fn update_route(
        &mut self,
        region_id: impl Into<String>,
        slot: WorkerSlot,
        owner_generation: OwnerGeneration,
        handoff_buffering: bool,
    ) -> BackendResult<()> {
        let rid = region_id.into();
        if let Some(existing) = self.routes.get(&rid) {
            if owner_generation < existing.owner_generation {
                return Err(BackendError::StaleOwnerGeneration {
                    expected: existing.owner_generation,
                    provided: owner_generation,
                });
            }
        }
        self.routes.insert(
            rid,
            RegionRoute {
                slot,
                owner_generation,
                handoff_buffering,
            },
        );
        Ok(())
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
            let queue = self
                .buffered_commands
                .entry(region_id.to_string())
                .or_default();
            if queue.len() >= self.max_buffered_per_region {
                return Err(BackendError::RateLimited(
                    "region handoff buffer full; retry shortly".into(),
                ));
            }
            queue.push_back(frame);
            return Ok(None);
        }
        Ok(Some((route.slot, frame)))
    }

    /// Flushes commands buffered during a rolling handoff, re-tagging them with the new `owner_generation`.
    pub fn flush_handoff_buffer(
        &mut self,
        region_id: &str,
    ) -> BackendResult<Vec<(WorkerSlot, UdsWorkerFrame)>> {
        let route = *self
            .routes
            .get(region_id)
            .ok_or_else(|| BackendError::NotFound(format!("route missing for {region_id}")))?;
        let mut flushed = Vec::new();
        if let Some(queue) = self.buffered_commands.get_mut(region_id) {
            while let Some(mut frame) = queue.pop_front() {
                frame.owner_generation = route.owner_generation;
                flushed.push((route.slot, frame));
            }
        }
        Ok(flushed)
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

    fn check_ip_rate(&mut self, client_ip: &str, now_ms: TimestampMs) -> BackendResult<()> {
        let entry = self
            .ip_rate
            .entry(client_ip.to_string())
            .or_insert((now_ms, 0));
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
        Ok(())
    }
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
