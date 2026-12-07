//! Admit physical drops before lethal strikes and publish private, epoch-fenced proximity results.
use super::Owner;
use crate::persistence::{
    StorageError,
    ground::{Player, Round, Settled, Spawn, rules::Hunting},
};
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use tbg_world_protocol::{ForageView, ServerMsg};
use tokio::{sync::oneshot, time::Instant};

type Completion = oneshot::Receiver<Result<Settled, StorageError>>;
pub(super) struct GroundState {
    pub hunting: Arc<Hunting>,
    pub queued: Vec<Spawn>,
    pending: Option<(Completion, Vec<Spawn>)>,
    next: Instant,
    retry_after: Option<Instant>,
    last: BTreeMap<i64, (u64, ForageView)>,
}
impl GroundState {
    pub fn new() -> Option<Self> {
        let root = std::env::var_os("TBG_ORIGINS_CONTENT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                let local = std::path::PathBuf::from("content");
                if local.is_dir() {
                    local
                } else {
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
                }
            });
        Some(Self {
            hunting: Arc::new(Hunting::load(&root)?),
            queued: Vec::new(),
            pending: None,
            next: Instant::now(),
            retry_after: None,
            last: BTreeMap::new(),
        })
    }
    pub fn unsettled_spawns(&self) -> usize {
        self.queued.len() + self.pending.as_ref().map_or(0, |(_, s)| s.len())
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some() || !self.queued.is_empty()
    }
}
impl Owner {
    pub(super) fn advance_ground(&mut self, now: Instant, accept_players: bool) {
        let g = &mut self.ground;
        if let Some((rx, _)) = &mut g.pending {
            let completed = match rx.try_recv() {
                Ok(result) => result,
                Err(oneshot::error::TryRecvError::Empty) => return,
                Err(_) => Err(StorageError::UnknownOutcome),
            };
            let Some((_, mut sent)) = g.pending.take() else {
                return;
            };
            match completed {
                Ok(Settled { views, pickups }) => {
                    // ADR-0067: every committed pickup counts for `collect_item` objectives.
                    for (who, region, item, quantity) in pickups {
                        if let Some(character) = u64::try_from(who)
                            .ok()
                            .and_then(tbg_world_core::CharacterId::new)
                        {
                            let region = u64::try_from(region)
                                .ok()
                                .and_then(tbg_world_core::RegionId::new);
                            self.chronicles.emit_collect(
                                character,
                                &item,
                                u32::from(quantity),
                                region,
                            );
                        }
                    }
                    for (p, inventory, drops) in views {
                        let Ok(id) = u64::try_from(p.id) else {
                            continue;
                        };
                        let Some(resident) = tbg_world_core::CharacterId::new(id)
                            .and_then(|id| self.residents.get_mut(&id))
                        else {
                            continue;
                        };
                        if resident.session.is_none() {
                            continue;
                        }
                        // ECO04: a pickup changed the bag's weapons: reread the belt once.
                        let instanced = Self::instanced(&self.world, resident);
                        if instanced && inventory.carriage_revision > resident.carriage_revision {
                            Self::reload_belt(&self.db, resident, p.id);
                        }
                        let Some(session) = resident.session.as_ref() else {
                            continue;
                        };
                        if session.lease.generation().get() != p.generation
                            || session.ground_epoch() != p.epoch
                            || session.lease.entity().region.get() != p.region as u64
                        {
                            continue;
                        }
                        if inventory.carriage_revision < resident.carriage_revision {
                            continue;
                        }
                        if !instanced {
                            if self
                                .world
                                .set_carried_weapons(resident.handle, inventory.carried_weapons)
                                .is_err()
                            {
                                continue;
                            }
                            resident.carriage_revision = inventory.carriage_revision;
                        }
                        let view = ForageView {
                            epoch: p.epoch,
                            inventory,
                            drops,
                        };
                        if g.last.get(&p.id).is_some_and(|(generation, old)| {
                            *generation == p.generation && *old == view
                        }) {
                            continue;
                        }
                        if let Some(slot) = session.reserve_control()
                            && session.send(ServerMsg::Forage(view.clone()), slot, now)
                        {
                            g.last.insert(p.id, (p.generation, view));
                        }
                    }
                }
                Err(error) => {
                    self.health.ground_store_retries =
                        self.health.ground_store_retries.saturating_add(1);
                    if self.health.ground_store_retries.is_power_of_two() {
                        tracing::warn!(
                            ?error,
                            queued = sent.len(),
                            "Ground inventory settlement will retry"
                        );
                    }
                    sent.append(&mut g.queued);
                    g.queued = sent;
                    g.retry_after = Some(now + Duration::from_millis(250));
                    return;
                }
            }
        }
        if g.retry_after.is_some_and(|at| now < at) {
            return;
        }
        g.retry_after = None;
        if g.queued.is_empty() && (now < g.next || !accept_players) {
            return;
        }
        // A nearby drop samples at 4 Hz (250 ms) instead of saturating the single writer at 20 Hz.
        // Idle inventories refresh every 2 seconds so quiet regions minimize DB work.
        let interval = if g.last.values().any(|(_, v)| !v.drops.is_empty()) {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(2)
        };
        g.next = now + interval;
        let players: Vec<_> = self
            .residents
            .iter()
            .filter_map(|(id, r)| {
                let s = r.session.as_ref()?;
                let view = self
                    .world
                    .region(r.handle.region)?
                    .entity_view(r.handle)
                    .ok()?;
                Some(Player {
                    id: id.get() as i64,
                    region: r.handle.region.get() as i64,
                    epoch: s.ground_epoch(),
                    generation: s.lease.generation().get(),
                    x: view.pose.position.x_cm,
                    z: view.pose.position.z_cm,
                    alive: view.hp > 0
                        && r.transfer.is_none()
                        && r.passage.is_none()
                        && !r.location.fenced(),
                })
            })
            .collect();
        g.last.retain(|id, _| {
            tbg_world_core::CharacterId::new(*id as u64)
                .and_then(|id| self.residents.get(&id))
                .is_some_and(|r| r.session.is_some())
        });
        if players.is_empty() && g.queued.is_empty() {
            return;
        }
        let job = Round {
            hunting: g.hunting.clone(),
            spawns: g.queued.clone(),
            players,
        };
        if let Ok(rx) = self.db.try_ground(job) {
            g.pending = Some((rx, std::mem::take(&mut g.queued)));
        }
    }
}
