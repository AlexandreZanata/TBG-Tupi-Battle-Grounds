//! Connect region-owned world bosses to the bounded durable PostgreSQL worker.

use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, SystemTime},
};
use tbg_world_core::{
    BossPhase, BossSnapshot, BossTelegraph, CharacterId, RegionId, TICKS_PER_SECOND,
};
use tokio::{sync::oneshot, time::Instant};

use super::Owner;
use crate::persistence::{
    StorageError,
    exp_boss::{
        self as db, Checkpoint, Encounter, Receipt, Reply, Request,
        catalog::{self, Definition},
    },
};

const CHECKPOINT_PERIOD: Duration = Duration::from_secs(1);
const IDLE_POLL: Duration = Duration::from_secs(2);

type SentMarker = (RegionId, u64, u32, BossPhase);
type Completion = oneshot::Receiver<Result<Reply, StorageError>>;

struct Pending {
    receiver: Completion,
    sent: Vec<SentMarker>,
}

struct Live {
    encounter: u64,
    definition: Definition,
    expires: SystemTime,
    terminal_at: Option<SystemTime>,
    written: Option<(u32, BossPhase)>,
}

pub(super) struct BossRuntime {
    root: PathBuf,
    bundle: catalog::Bundle,
    live: BTreeMap<RegionId, Live>,
    receipts: BTreeMap<CharacterId, Receipt>,
    rejections: BTreeMap<u64, bool>,
    pending: Option<Pending>,
    next: Instant,
    retry_until: Instant,
}

impl BossRuntime {
    pub fn new() -> Option<Self> {
        let root = std::env::var_os("TBG_ORIGINS_CONTENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let local = PathBuf::from("content");
                if local.is_dir() {
                    local
                } else {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
                }
            });
        let bundle = catalog::load(&root)?;
        let now = Instant::now();
        Some(Self {
            root,
            bundle,
            live: BTreeMap::new(),
            receipts: BTreeMap::new(),
            rejections: BTreeMap::new(),
            pending: None,
            next: now,
            retry_until: now,
        })
    }

    pub fn busy(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|pending| !pending.sent.is_empty())
            || self.live.values().any(|entry| entry.written.is_none())
    }
}

#[derive(Serialize)]
pub(super) struct BossStatus {
    pub encounter: u64,
    pub boss_id: String,
    pub name_pt_br: String,
    pub name_en_us: String,
    pub content_revision: u32,
    pub region: u64,
    pub entity_id: Option<u64>,
    pub entity_generation: Option<u64>,
    pub visual_scale_permille: u16,
    pub hp: u32,
    pub max_hp: u32,
    pub phase: u8,
    pub remaining_seconds: u32,
    pub participants: u16,
    pub damage: u32,
    pub eligible_damage: u32,
    pub estimated_coins: u64,
    pub settled: Option<(u64, u16)>,
    pub wallet_balance: Option<u64>,
    pub wallet_revision: Option<u64>,
    pub telegraph: Option<BossTelegraph>,
}

impl Owner {
    pub(super) fn advance_boss(&mut self, now: Instant, scouting: bool) {
        self.receive_boss(now);
        let wall = SystemTime::now();
        self.prune_bosses(wall);
        if self.boss.pending.is_some() || now < self.boss.retry_until {
            return;
        }
        let finalizing = self.boss.live.values().any(|entry| {
            entry.terminal_at.is_some() && entry.written.is_none_or(|(_, phase)| !phase.terminal())
        });
        if scouting && now < self.boss.next && !finalizing {
            return;
        }
        self.queue_boss(now, wall, scouting);
    }

    pub(super) fn boss_busy(&self) -> bool {
        self.boss.busy()
            || self.boss.live.iter().any(|(&region, entry)| {
                self.world
                    .region(region)
                    .and_then(|r| r.boss())
                    .is_some_and(|(snapshot, _)| {
                        entry.written != Some((snapshot.elapsed_ticks, snapshot.phase))
                    })
            })
    }

    fn receive_boss(&mut self, now: Instant) {
        let Some(pending) = &mut self.boss.pending else {
            return;
        };
        let result = match pending.receiver.try_recv() {
            Ok(result) => result,
            Err(oneshot::error::TryRecvError::Empty) => return,
            Err(oneshot::error::TryRecvError::Closed) => Err(StorageError::UnknownOutcome),
        };
        let Some(pending) = self.boss.pending.take() else {
            return;
        };
        let Ok(reply) = result else {
            self.boss.retry_until = now + CHECKPOINT_PERIOD;
            return;
        };
        for (region, id, ticks, phase) in pending.sent {
            if reply.cancelled_admissions.contains(&id) {
                self.remove_boss(region, id);
                continue;
            }
            if let Some(entry) = self
                .boss
                .live
                .get_mut(&region)
                .filter(|entry| entry.encounter == id)
            {
                entry.written = Some((ticks, phase));
            }
        }
        if reply
            .active_revision
            .is_some_and(|revision| revision != self.boss.bundle.revision)
            && let Some(current) = catalog::load(&self.boss.root)
            && reply.active_revision == Some(current.revision)
        {
            self.boss.bundle = current;
        }
        let active_bundle = reply.active_revision == Some(self.boss.bundle.revision);
        for event in reply.encounters {
            self.accept_boss(event, active_bundle);
        }
        for (&region, live) in &self.boss.live {
            if live.terminal_at.is_some() || live.written.is_none() {
                continue;
            }
            let identities = reply
                .identities
                .iter()
                .filter(|&(character, _)| {
                    self.residents.get(character).is_some_and(|resident| {
                        resident.handle.region == region && resident.session.is_some()
                    })
                })
                .map(|(&character, identity)| (character, identity.clone()))
                .collect();
            self.world.set_world_boss_identities(region, identities);
        }
        for (&character, receipt) in &reply.receipts {
            if let Some(resident) = self.residents.get_mut(&character)
                && receipt.wallet.revision > resident.wallet.revision
            {
                resident.wallet = receipt.wallet;
            }
        }
        self.boss.receipts = reply.receipts;
    }

    fn accept_boss(&mut self, encounter: Encounter, active_bundle: bool) {
        let Encounter {
            id,
            region,
            key,
            definition,
            snapshot,
            ends_at,
            cancel_requested,
            event_revision,
            admission_deadline,
        } = encounter;
        self.boss.rejections.remove(&id);
        if let Some(live) = self.boss.live.get_mut(&region) {
            if live.encounter == id {
                if let Some(ends_at) = ends_at {
                    live.expires = ends_at;
                }
                if cancel_requested {
                    self.world.fail_world_boss(region, id);
                }
            }
            return;
        }
        if cancel_requested
            || admission_deadline.is_some_and(|deadline| SystemTime::now() >= deadline)
        {
            self.boss.rejections.insert(id, true);
            return;
        }
        if definition.is_none()
            && (!active_bundle
                || event_revision
                    .is_some_and(|revision| self.boss.bundle.revision.number != revision))
        {
            return;
        }
        let Some(definition) =
            definition.or_else(|| self.boss.bundle.definitions.get(&key).cloned())
        else {
            self.boss.rejections.insert(id, false);
            return;
        };
        if !self.boss_matches_region(region, &key, &definition) {
            self.boss.rejections.insert(id, false);
            return;
        }
        let same_boss = self
            .world
            .region(region)
            .and_then(|region| region.boss())
            .is_some_and(|(state, _)| state.encounter == id);
        if !same_boss
            && self
                .world
                .spawn_world_boss(
                    region,
                    id,
                    &definition.placeholder_catalog_key,
                    definition.home,
                    definition.rules.clone(),
                    snapshot.clone(),
                )
                .is_err()
        {
            // Regional capacity can recover; leave this bounded request pending.
            return;
        }
        let written = snapshot.map(|state| (state.elapsed_ticks, state.phase));
        let expires = ends_at.unwrap_or_else(|| {
            SystemTime::now()
                + Duration::from_secs(u64::from(
                    definition.rules.encounter_ticks.div_ceil(TICKS_PER_SECOND),
                ))
        });
        self.boss.live.insert(
            region,
            Live {
                encounter: id,
                definition,
                expires,
                terminal_at: None,
                written,
            },
        );
    }

    fn boss_matches_region(
        &self,
        region: RegionId,
        boss_key: &str,
        definition: &Definition,
    ) -> bool {
        definition.valid()
            && definition.id == boss_key
            && self.world.region(region).is_some_and(|owner| {
                owner.definition().key() == definition.region
                    && owner
                        .definition()
                        .is_walkable(definition.home, definition.rules.footprint_cm)
            })
            && definition
                .ground_loot
                .items
                .iter()
                .all(|item| self.ground.hunting.catalog.items.contains_key(item))
    }

    fn prune_bosses(&mut self, wall: SystemTime) {
        let mut removals = Vec::new();
        for (&region, entry) in &mut self.boss.live {
            let current = self
                .world
                .region(region)
                .and_then(|region| region.boss())
                .map(|(state, _)| state.phase);
            if current.is_some_and(BossPhase::terminal) {
                let died = *entry.terminal_at.get_or_insert(wall);
                let persisted = entry.written.is_some_and(|(_, phase)| phase.terminal());
                if persisted
                    && wall.duration_since(died).unwrap_or_default() >= Duration::from_secs(3)
                {
                    removals.push((region, entry.encounter));
                }
            } else if wall >= entry.expires {
                self.world.fail_world_boss(region, entry.encounter);
            }
        }
        for (region, id) in removals {
            self.remove_boss(region, id);
        }
    }

    fn remove_boss(&mut self, region: RegionId, id: u64) {
        if self
            .boss
            .live
            .get(&region)
            .is_some_and(|entry| entry.encounter == id)
        {
            self.world.remove_world_boss(region, id);
            self.world
                .set_world_boss_identities(region, BTreeMap::new());
            self.boss.live.remove(&region);
        }
    }

    fn queue_boss(&mut self, now: Instant, wall: SystemTime, scouting: bool) {
        let mut checkpoints = Vec::new();
        let mut sent = Vec::new();
        for (&region, live) in &self.boss.live {
            let Some(owner) = self.world.region(region) else {
                continue;
            };
            let Some((snapshot, _)) = owner.boss() else {
                continue;
            };
            if live.written == Some((snapshot.elapsed_ticks, snapshot.phase)) {
                continue;
            }
            let hunting = self.ground.hunting.clone();
            let drops = if snapshot.phase == BossPhase::Defeated {
                db::loot::scatter(
                    snapshot,
                    region,
                    owner.definition(),
                    &live.definition.ground_loot,
                    &hunting,
                    live.terminal_at.unwrap_or(wall),
                )
            } else {
                Vec::new()
            };
            sent.push((
                region,
                snapshot.encounter,
                snapshot.elapsed_ticks,
                snapshot.phase,
            ));
            checkpoints.push(Checkpoint {
                region,
                snapshot: snapshot.clone(),
                definition: live.definition.clone(),
                hunting,
                drops,
            });
        }
        if !scouting && checkpoints.is_empty() && self.boss.rejections.is_empty() {
            return;
        }
        let players = self
            .residents
            .iter()
            .filter_map(|(id, resident)| {
                resident
                    .session
                    .as_ref()
                    .and_then(|_| i64::try_from(id.get()).ok())
            })
            .collect();
        let rejections = self
            .boss
            .rejections
            .iter()
            .map(|(&id, &cancelled)| (id, cancelled))
            .collect();
        if let Ok(receiver) = self.db.try_boss(Request {
            checkpoints,
            players,
            rejections,
            scouting,
        }) {
            self.boss.pending = Some(Pending { receiver, sent });
            self.boss.rejections.clear();
            self.boss.next = now
                + if self.boss.live.is_empty() {
                    IDLE_POLL
                } else {
                    CHECKPOINT_PERIOD
                };
        }
    }

    pub(super) fn boss_status(&self, character: CharacterId) -> Option<BossStatus> {
        let resident = self.residents.get(&character)?;
        let region = resident.handle.region;
        let receipt = self.boss.receipts.get(&character);
        if let Some(live) = self
            .boss
            .live
            .get(&region)
            .filter(|entry| entry.written.is_some())
        {
            let owner = self.world.region(region)?;
            let (snapshot, handle) = owner.boss()?;
            if let Some(receipt) = receipt.filter(|r| r.encounter == snapshot.encounter) {
                let mut status = BossStatus::from_receipt(receipt);
                status.entity_id = Some(handle.id.get());
                status.entity_generation = Some(handle.generation.get());
                return Some(status);
            }
            let mut status =
                BossStatus::for_definition(&live.definition, snapshot.encounter, region);
            status.hp = snapshot.hp;
            status.phase = snapshot.phase as u8;
            status.remaining_seconds = live
                .expires
                .duration_since(SystemTime::now())
                .unwrap_or_default()
                .as_secs() as u32;
            status.entity_id = Some(handle.id.get());
            status.entity_generation = Some(handle.generation.get());
            status.participants = owner.boss_participant_count() as u16;
            status.telegraph = snapshot.telegraph();
            status.damage = snapshot
                .contributions
                .values()
                .find(|row| row.character == character)
                .map_or(0, |row| row.damage);
            status.eligible_damage = snapshot_eligible_damage(snapshot);
            if status.eligible_damage > 0
                && snapshot
                    .contributions
                    .values()
                    .any(|row| row.character == character && snapshot.eligible(row))
            {
                status.estimated_coins = live.definition.reward.pool * u64::from(status.damage)
                    / u64::from(status.eligible_damage);
            }
            return Some(status);
        }
        receipt.map(BossStatus::from_receipt)
    }
}

fn snapshot_eligible_damage(snapshot: &BossSnapshot) -> u32 {
    snapshot
        .contributions
        .values()
        .filter(|row| snapshot.eligible(row))
        .map(|row| row.damage)
        .sum()
}

impl BossStatus {
    fn for_definition(definition: &Definition, encounter: u64, region: RegionId) -> Self {
        Self {
            encounter,
            boss_id: definition.id.clone(),
            name_pt_br: definition.name_pt_br.clone(),
            name_en_us: definition.name_en_us.clone(),
            content_revision: definition.bundle_revision.unwrap_or(definition.revision),
            region: region.get(),
            entity_id: None,
            entity_generation: None,
            visual_scale_permille: definition.visual_scale_permille,
            hp: 0,
            max_hp: definition.rules.max_health,
            phase: BossPhase::Preparing as u8,
            remaining_seconds: 0,
            participants: 0,
            damage: 0,
            eligible_damage: 0,
            estimated_coins: 0,
            settled: None,
            wallet_balance: None,
            wallet_revision: None,
            telegraph: None,
        }
    }

    fn from_receipt(receipt: &Receipt) -> Self {
        let mut status =
            Self::for_definition(&receipt.definition, receipt.encounter, receipt.region);
        status.phase = BossPhase::Defeated as u8;
        status.damage = receipt.damage;
        status.eligible_damage = receipt.eligible_damage;
        status.settled = Some((receipt.coins, receipt.rank));
        status.wallet_balance = Some(receipt.wallet.balance);
        status.wallet_revision = Some(receipt.wallet.revision);
        status
    }
}
