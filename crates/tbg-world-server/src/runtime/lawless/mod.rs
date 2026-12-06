//! ADR-0057 Lawless Frontier server runtime manager: event-driven physical loot bags,
//! deadline-scheduled disputable world events, mount caravans, clans/alliances, parties,
//! and AOI/Clan/Party scoped chat with sliding-window rate limits.

mod bags;
mod events;
mod social;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use tbg_world_core::{CharacterId, Position};
use tbg_world_protocol::{WorldEventKind, WorldEventRow};
use tokio::sync::{
    OwnedSemaphorePermit,
    oneshot::{self, error::TryRecvError},
};
use tokio::time::Instant;

use super::Owner;
use crate::persistence::{
    StorageError, caravan, clan,
    life::bags::{ActiveBag, BagOutcome},
    social::{ChatModOutcome, PartyOutcome, SocialMeta},
    world_events::ClaimOutcome,
};

pub(super) type Received<T> = oneshot::Receiver<Result<T, StorageError>>;

pub(crate) struct PendingOp<T> {
    pub slot: OwnedSemaphorePermit,
    pub rx: Received<T>,
}

/// Active interruptible world-event channel held by one resident.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ActiveChannel {
    pub occurrence_id: u64,
    pub _kind: WorldEventKind,
    pub region_id: u64,
    pub start_pos: Position,
    pub start_hp: u16,
    pub finish_at: Instant,
    pub last_progress_sent: Instant,
}

/// Per-resident Lawless Frontier state (social caches, rate limits, active channel, pending ops).
pub(crate) struct ResidentLawless {
    pub guild_id: Option<u64>,
    pub guild_tag: String,
    pub party_id: Option<u64>,
    pub blocked: BTreeSet<i64>,
    pub muted_until: Option<Instant>,
    pub chat_stamps: VecDeque<Instant>,
    pub channel: Option<ActiveChannel>,
    pub meta_loaded: bool,
    pub meta_rx: Option<Received<SocialMeta>>,
    pub events_sent_version: u64,
    pub bags_sent_version: u64,
    pub pending_bag: Option<PendingOp<BagOutcome>>,
    pub pending_event: Option<PendingOp<ClaimOutcome>>,
    pub pending_caravan: Option<PendingOp<caravan::CaravanOutcome>>,
    pub pending_clan: Option<PendingOp<clan::ClanOutcome>>,
    pub pending_party: Option<PendingOp<PartyOutcome>>,
    pub pending_chat_mod: Option<PendingOp<ChatModOutcome>>,
}

impl Default for ResidentLawless {
    fn default() -> Self {
        Self {
            guild_id: None,
            guild_tag: String::new(),
            party_id: None,
            blocked: BTreeSet::new(),
            muted_until: None,
            chat_stamps: VecDeque::new(),
            channel: None,
            meta_loaded: false,
            meta_rx: None,
            events_sent_version: 0,
            bags_sent_version: 0,
            pending_bag: None,
            pending_event: None,
            pending_caravan: None,
            pending_clan: None,
            pending_party: None,
            pending_chat_mod: None,
        }
    }
}

impl ResidentLawless {
    pub(super) fn on_session_reattach(&mut self) {
        self.events_sent_version = 0;
        self.bags_sent_version = 0;
        self.channel = None;
    }
}

/// World-scoped Lawless Frontier caches and deadline schedulers (zero per-tick DB polling).
pub(super) struct LawlessRuntime {
    pub active_events: Vec<WorldEventRow>,
    pub events_version: u64,
    pub events_dirty: bool,
    pub next_event_sync: Instant,
    pub event_sync_rx: Option<Received<Vec<WorldEventRow>>>,
    pub active_bags: BTreeMap<i64, Vec<ActiveBag>>,
    pub bags_version: u64,
    pub bags_dirty: bool,
    pub next_bag_sync: Instant,
    pub bag_sync_rx: Option<Received<BTreeMap<i64, Vec<ActiveBag>>>>,
    pub next_contract_expiry: Instant,
    pub contract_expiry_rx: Option<Received<usize>>,
}

impl Default for LawlessRuntime {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            active_events: Vec::new(),
            events_version: 1,
            events_dirty: true,
            next_event_sync: now + Duration::from_secs(2),
            event_sync_rx: None,
            active_bags: BTreeMap::new(),
            bags_version: 1,
            bags_dirty: true,
            next_bag_sync: now + Duration::from_secs(2),
            bag_sync_rx: None,
            next_contract_expiry: now + Duration::from_secs(30),
            contract_expiry_rx: None,
        }
    }
}

impl Owner {
    /// Mark active world loot bags dirty so the next sync pushes updated markers to affected regions.
    pub(super) fn mark_loot_bags_dirty(&mut self) {
        self.lawless.bags_dirty = true;
    }

    /// Cancel any active world-event channel on `character` (e.g., on defeat or region transfer).
    pub(super) fn cancel_world_event_channel(&mut self, character: CharacterId, now: Instant) {
        self.interrupt_channel(character, now);
    }

    /// Advance all Lawless Frontier timers, completions, channels, and dirty broadcasts.
    pub(super) fn advance_lawless(&mut self, now: Instant, running: bool) {
        self.poll_social_meta(now);
        self.advance_world_events(now, running);
        self.advance_bags_and_caravans(now, running);
        self.advance_clans_parties_chat(now);
    }

    fn poll_social_meta(&mut self, now: Instant) {
        let caravan_cfg = self.catalog.lawless_or_default().caravans;
        let ids: Vec<CharacterId> = self.residents.keys().copied().collect();
        for cid in ids {
            let Some(resident) = self.residents.get_mut(&cid) else {
                continue;
            };
            if let Some(rx) = &mut resident.lawless.meta_rx {
                match rx.try_recv() {
                    Ok(Ok(meta)) => {
                        resident.lawless.meta_rx = None;
                        resident.lawless.meta_loaded = true;
                        resident.lawless.guild_id = meta.guild_id;
                        resident.lawless.guild_tag = meta.guild_tag;
                        resident.lawless.party_id = meta.party_id;
                        resident.lawless.blocked = meta.blocked_characters;
                        resident.lawless.muted_until = (meta.muted_seconds_left > 0)
                            .then(|| now + Duration::from_secs(u64::from(meta.muted_seconds_left)));
                        let handle = resident.handle;
                        let _ = self.world.set_cargo_tier(handle, meta.cargo_tier);
                    }
                    Ok(Err(_)) | Err(TryRecvError::Closed) => {
                        resident.lawless.meta_rx = None;
                    }
                    Err(TryRecvError::Empty) => {}
                }
            } else if !resident.lawless.meta_loaded && resident.session.is_some() {
                let mount = self
                    .world
                    .region(resident.handle.region)
                    .and_then(|r| r.active_mount_info(resident.handle));
                let (mid, cap) = match mount {
                    Some((id, key)) => (Some(id), caravan_cfg.capacity_for_mount_key(&key)),
                    None => (None, 0),
                };
                if let Ok(who) = i64::try_from(cid.get())
                    && let Ok(rx) = self.db.try_load_social_meta(who, mid, cap)
                {
                    resident.lawless.meta_rx = Some(rx);
                }
            }
        }
    }
}
