//! Runtime scheduling, interruptible channeling, and atomic completion of disputable world events.

use std::time::Duration;

use tbg_world_core::CharacterId;
use tbg_world_protocol::{
    ResultCode, ServerMsg, WorldEventAction, WorldEventKind, WorldEventResult, WorldEventsView,
};
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::Instant;

use super::{ActiveChannel, PendingOp};
use crate::persistence::world_events::{ClaimRequest, WORLD_EVENT_REACH_CM};
use crate::runtime::Owner;

const EVENT_SYNC_INTERVAL: Duration = Duration::from_secs(15);
const CHANNEL_MOVE_TOLERANCE_SQ: i64 = 80 * 80;
const CHANNEL_PROGRESS_INTERVAL: Duration = Duration::from_millis(500);

impl Owner {
    pub(crate) fn start_world_event(
        &mut self,
        character: CharacterId,
        action: WorldEventAction,
        now: Instant,
    ) -> ResultCode {
        let lawless_cfg = self.catalog.lawless_or_default().clone();
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::Busy;
        };
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::Busy;
        };
        let epoch = session.epoch().get();
        let handle = resident.handle;
        let region_id = handle.region.get();
        match action {
            WorldEventAction::Inspect => {
                let (chan_id, chan_ms) = resident.lawless.channel.map_or((0, 0), |c| {
                    (
                        c.occurrence_id,
                        c.finish_at
                            .saturating_duration_since(now)
                            .as_millis()
                            .min(u128::from(u16::MAX)) as u16,
                    )
                });
                let view = WorldEventsView {
                    epoch,
                    result: WorldEventResult::Ready,
                    channeling_occurrence: chan_id,
                    channel_remaining_ms: chan_ms,
                    reward_summary: String::new(),
                    events: self.lawless.active_events.clone(),
                };
                if let Some(slot) = session.reserve_control() {
                    let _ = session.send(ServerMsg::WorldEvents(view), slot, now);
                }
                ResultCode::Accepted
            }
            WorldEventAction::Cancel => {
                resident.lawless.channel = None;
                let view = WorldEventsView {
                    epoch,
                    result: WorldEventResult::Interrupted,
                    channeling_occurrence: 0,
                    channel_remaining_ms: 0,
                    reward_summary: String::new(),
                    events: self.lawless.active_events.clone(),
                };
                if let Some(slot) = session.reserve_control() {
                    let _ = session.send(ServerMsg::WorldEvents(view), slot, now);
                }
                ResultCode::Accepted
            }
            WorldEventAction::Interact { occurrence_id } => {
                if !lawless_cfg.flags.world_events_enabled {
                    return ResultCode::RuleRejected;
                }
                if resident.lawless.pending_event.is_some() {
                    return ResultCode::Busy;
                }
                let Some(ev) = self
                    .lawless
                    .active_events
                    .iter()
                    .find(|e| e.occurrence_id == occurrence_id)
                    .copied()
                else {
                    let view = WorldEventsView {
                        epoch,
                        result: WorldEventResult::Expired,
                        channeling_occurrence: 0,
                        channel_remaining_ms: 0,
                        reward_summary: String::new(),
                        events: self.lawless.active_events.clone(),
                    };
                    if let Some(slot) = session.reserve_control() {
                        let _ = session.send(ServerMsg::WorldEvents(view), slot, now);
                    }
                    return ResultCode::Accepted;
                };
                let Some(entity) = self
                    .world
                    .region(handle.region)
                    .and_then(|r| r.entity_view(handle).ok())
                else {
                    return ResultCode::RuleRejected;
                };
                if entity.hp == 0 || u64::from(ev.region_id) != region_id {
                    return ResultCode::RuleRejected;
                }
                let dx = i64::from(entity.pose.position.x_cm) - i64::from(ev.x_cm);
                let dz = i64::from(entity.pose.position.z_cm) - i64::from(ev.z_cm);
                if dx * dx + dz * dz > WORLD_EVENT_REACH_CM.pow(2) {
                    let view = WorldEventsView {
                        epoch,
                        result: WorldEventResult::OutOfRange,
                        channeling_occurrence: 0,
                        channel_remaining_ms: 0,
                        reward_summary: String::new(),
                        events: self.lawless.active_events.clone(),
                    };
                    if let Some(slot) = session.reserve_control() {
                        let _ = session.send(ServerMsg::WorldEvents(view), slot, now);
                    }
                    return ResultCode::Accepted;
                }
                let dur_s = match ev.kind {
                    WorldEventKind::AncestralTreasure => {
                        u64::from(lawless_cfg.world_events.treasure_channel_s)
                    }
                    WorldEventKind::AncestralVein => 2,
                };
                let finish_at = now + Duration::from_secs(dur_s);
                resident.lawless.channel = Some(ActiveChannel {
                    occurrence_id,
                    _kind: ev.kind,
                    region_id,
                    start_pos: entity.pose.position,
                    start_hp: entity.hp,
                    finish_at,
                    last_progress_sent: now,
                });
                resident.chronicles.world_event = Some(match ev.kind {
                    WorldEventKind::AncestralTreasure => "ancestral_treasure",
                    WorldEventKind::AncestralVein => "ancestral_vein",
                });
                let view = WorldEventsView {
                    epoch,
                    result: WorldEventResult::ChannelStarted,
                    channeling_occurrence: occurrence_id,
                    channel_remaining_ms: (dur_s * 1000).min(u64::from(u16::MAX)) as u16,
                    reward_summary: String::new(),
                    events: self.lawless.active_events.clone(),
                };
                if let Some(slot) = session.reserve_control() {
                    let _ = session.send(ServerMsg::WorldEvents(view), slot, now);
                }
                ResultCode::Accepted
            }
        }
    }

    pub(super) fn interrupt_channel(&mut self, character: CharacterId, now: Instant) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        if resident.lawless.channel.take().is_none() {
            return;
        }
        if let Some(session) = resident.session.as_ref()
            && let Some(slot) = session.reserve_control()
        {
            let _ = session.send(
                ServerMsg::WorldEvents(WorldEventsView {
                    epoch: session.epoch().get(),
                    result: WorldEventResult::Interrupted,
                    channeling_occurrence: 0,
                    channel_remaining_ms: 0,
                    reward_summary: String::new(),
                    events: self.lawless.active_events.clone(),
                }),
                slot,
                now,
            );
        }
    }

    pub(super) fn advance_world_events(&mut self, now: Instant, running: bool) {
        let lawless_cfg = self.catalog.lawless_or_default().clone();

        // 1. Poll background scheduler sync.
        if let Some(rx) = &mut self.lawless.event_sync_rx {
            match rx.try_recv() {
                Ok(Ok(events)) => {
                    self.lawless.event_sync_rx = None;
                    if events != self.lawless.active_events {
                        self.lawless.active_events = events;
                        self.lawless.events_version = self.lawless.events_version.saturating_add(1);
                    }
                }
                Ok(Err(_)) | Err(TryRecvError::Closed) => {
                    self.lawless.event_sync_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if running
            && self.lawless.event_sync_rx.is_none()
            && (self.lawless.events_dirty || now >= self.lawless.next_event_sync)
        {
            let online = self
                .residents
                .values()
                .filter(|r| r.session.is_some())
                .count();
            self.lawless.events_dirty = false;
            self.lawless.next_event_sync = now + EVENT_SYNC_INTERVAL;
            if let Ok(rx) = self.db.try_world_events_sync(
                lawless_cfg.world_events,
                online,
                lawless_cfg.flags.red_zones_enabled,
                lawless_cfg.flags.world_events_enabled,
            ) {
                self.lawless.event_sync_rx = Some(rx);
            }
        }

        // 2. Check active channels (O(channeling) only) & completed event claims.
        let ids: Vec<CharacterId> = self.residents.keys().copied().collect();
        let mut events_changed = false;
        for cid in ids {
            let mut completed_claim: Option<ClaimRequest> = None;
            let mut interrupted = false;
            let mut progress_ms: Option<(u64, u16)> = None;
            {
                let Some(resident) = self.residents.get_mut(&cid) else {
                    continue;
                };
                // Finish in-flight claim DB transaction.
                if let Some(pending) = &mut resident.lawless.pending_event {
                    match pending.rx.try_recv() {
                        Ok(Ok(outcome)) => {
                            let pending = resident.lawless.pending_event.take().unwrap();
                            // ADR-0067: a committed claim feeds `world_event` objectives.
                            let kind = resident.chronicles.world_event.take();
                            if let Some(kind) = kind.filter(|_| {
                                matches!(
                                    outcome.result,
                                    WorldEventResult::Claimed | WorldEventResult::Collected
                                )
                            }) {
                                self.chronicles.emit_kind(
                                    cid,
                                    tbg_world_backend::content::QuestObjectiveKind::WorldEvent,
                                    kind,
                                    1,
                                    Some(resident.handle.region),
                                );
                            }
                            if let Some((bal, rev)) = outcome.new_wallet {
                                resident.wallet.balance = bal;
                                resident.wallet.revision = rev;
                            }
                            if outcome.changed {
                                self.lawless.active_events = outcome.events.clone();
                                self.lawless.events_version =
                                    self.lawless.events_version.saturating_add(1);
                                events_changed = true;
                            }
                            if let Some(session) = resident.session.as_ref() {
                                let _ = session.send(
                                    ServerMsg::WorldEvents(WorldEventsView {
                                        epoch: session.epoch().get(),
                                        result: outcome.result,
                                        channeling_occurrence: 0,
                                        channel_remaining_ms: 0,
                                        reward_summary: outcome.summary,
                                        events: self.lawless.active_events.clone(),
                                    }),
                                    pending.slot,
                                    now,
                                );
                            }
                            resident.lawless.events_sent_version = self.lawless.events_version;
                        }
                        Ok(Err(_)) | Err(TryRecvError::Closed) => {
                            resident.lawless.pending_event = None;
                        }
                        Err(TryRecvError::Empty) => {}
                    }
                }

                // Advance active channel.
                if let Some(chan) = &mut resident.lawless.channel {
                    let entity = self
                        .world
                        .region(resident.handle.region)
                        .and_then(|r| r.entity_view(resident.handle).ok());
                    if let Some(ev) = entity {
                        let dx = i64::from(ev.pose.position.x_cm) - i64::from(chan.start_pos.x_cm);
                        let dz = i64::from(ev.pose.position.z_cm) - i64::from(chan.start_pos.z_cm);
                        if resident.session.is_none()
                            || resident.handle.region.get() != chan.region_id
                            || ev.hp == 0
                            || ev.hp < chan.start_hp
                            || dx * dx + dz * dz > CHANNEL_MOVE_TOLERANCE_SQ
                        {
                            interrupted = true;
                            resident.lawless.channel = None;
                        } else if now >= chan.finish_at {
                            let occ = chan.occurrence_id;
                            resident.lawless.channel = None;
                            if let Ok(who) = i64::try_from(cid.get()) {
                                completed_claim = Some(ClaimRequest {
                                    who,
                                    occurrence_id: occ,
                                    region_id: resident.handle.region.get() as i64,
                                    pos_x_cm: ev.pose.position.x_cm,
                                    pos_z_cm: ev.pose.position.z_cm,
                                    content_revision: i64::from(self.catalog.revision()),
                                });
                            }
                        } else if now.saturating_duration_since(chan.last_progress_sent)
                            >= CHANNEL_PROGRESS_INTERVAL
                        {
                            chan.last_progress_sent = now;
                            let rem = chan
                                .finish_at
                                .saturating_duration_since(now)
                                .as_millis()
                                .min(u128::from(u16::MAX))
                                as u16;
                            progress_ms = Some((chan.occurrence_id, rem));
                        }
                    } else {
                        interrupted = true;
                        resident.lawless.channel = None;
                    }
                }
            }

            if interrupted {
                if let Some(resident) = self.residents.get(&cid)
                    && let Some(session) = resident.session.as_ref()
                    && let Some(slot) = session.reserve_control()
                {
                    let _ = session.send(
                        ServerMsg::WorldEvents(WorldEventsView {
                            epoch: session.epoch().get(),
                            result: WorldEventResult::Interrupted,
                            channeling_occurrence: 0,
                            channel_remaining_ms: 0,
                            reward_summary: String::new(),
                            events: self.lawless.active_events.clone(),
                        }),
                        slot,
                        now,
                    );
                }
            } else if let Some((occ, rem_ms)) = progress_ms {
                if let Some(resident) = self.residents.get(&cid)
                    && let Some(session) = resident.session.as_ref()
                    && let Some(slot) = session.reserve_control()
                {
                    let _ = session.send(
                        ServerMsg::WorldEvents(WorldEventsView {
                            epoch: session.epoch().get(),
                            result: WorldEventResult::ChannelStarted,
                            channeling_occurrence: occ,
                            channel_remaining_ms: rem_ms,
                            reward_summary: String::new(),
                            events: self.lawless.active_events.clone(),
                        }),
                        slot,
                        now,
                    );
                }
            } else if let Some(req) = completed_claim
                && let Some(resident) = self.residents.get_mut(&cid)
                && let Some(session) = resident.session.as_ref()
                && let Some(slot) = session.reserve_control()
                && let Ok(rx) = self.db.try_world_event_claim(lawless_cfg.world_events, req)
            {
                resident.lawless.pending_event = Some(PendingOp { slot, rx });
            }
        }
        let _ = events_changed;

        // 3. Push event list ONLY to residents whose cached version is behind (zero idle traffic).
        let ver = self.lawless.events_version;
        let events = &self.lawless.active_events;
        for resident in self.residents.values_mut() {
            if resident.lawless.events_sent_version == ver {
                continue;
            }
            let Some(session) = resident.session.as_ref() else {
                continue;
            };
            let Some(slot) = session.reserve_control() else {
                continue;
            };
            let (chan_id, chan_ms) = resident.lawless.channel.map_or((0, 0), |c| {
                (
                    c.occurrence_id,
                    c.finish_at
                        .saturating_duration_since(now)
                        .as_millis()
                        .min(u128::from(u16::MAX)) as u16,
                )
            });
            if session.send(
                ServerMsg::WorldEvents(WorldEventsView {
                    epoch: session.epoch().get(),
                    result: WorldEventResult::Ready,
                    channeling_occurrence: chan_id,
                    channel_remaining_ms: chan_ms,
                    reward_summary: String::new(),
                    events: events.clone(),
                }),
                slot,
                now,
            ) {
                resident.lawless.events_sent_version = ver;
            }
        }
    }
}
