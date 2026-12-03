//! ECO04 individual weapons on a resident: install the belt persistence confirmed, push the
//! live belt to its owner, and record wear off the tick. Wear is written monotonically per
//! repair generation, batched so a shot never waits for PostgreSQL, and always settled
//! before the resident retires, hands over or the process cuts over.
use std::time::Duration;

use tbg_world_core::{ArmedWeapon, CharacterId, EntityHandle, RegionState, WorldState};
use tbg_world_protocol::{ArsenalView, ServerMsg, WEAPON_IN_BAG, WeaponCard, WeaponStats};
use tokio::sync::oneshot::{self, error::TryRecvError};
use tokio::time::Instant;

use super::{Owner, Resident};
use crate::persistence::{Database, StorageError, armory::Wear};

/// Shots of wear worth one write; a broken weapon or an idle character writes sooner.
const WEAR_BATCH: u16 = 5;
const WEAR_IDLE: Duration = Duration::from_secs(10);
const RETRY_PERIOD: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct Armory {
    /// The carried cards persistence last confirmed (provenance; live wear comes from the actor).
    cards: Vec<WeaponCard>,
    /// What PostgreSQL holds per instance: (instance, repairs, durability).
    saved: Vec<([u8; 16], u32, u16)>,
    worn_since: Option<Instant>,
    flight: Option<(Vec<Wear>, oneshot::Receiver<Result<(), StorageError>>)>,
    retry_at: Option<Instant>,
    sent: Option<ArsenalView>,
    reload: Option<oneshot::Receiver<Result<(u64, Vec<WeaponCard>), StorageError>>>,
}

fn armed(card: &WeaponCard) -> ArmedWeapon {
    ArmedWeapon {
        instance: u128::from_be_bytes(card.instance),
        weapon_id: card.weapon_id,
        upgrade: card.upgrade,
        durability: card.durability,
        max_durability: card.max_durability,
        maintenance: card.repairs,
    }
}

/// The live belt: wear from the actor, profile from the region's weapon rules.
fn wear_of(region: &RegionState, handle: EntityHandle) -> Vec<ArmedWeapon> {
    region
        .arsenal(handle)
        .ok()
        .flatten()
        .map_or_else(Vec::new, |(weapons, _)| weapons)
}

impl Armory {
    /// A new session has seen nothing yet.
    pub(super) fn forget_sent(&mut self) {
        self.sent = None;
    }

    /// The carried cards of a view, in belt order.
    pub(super) fn belt(cards: &[WeaponCard]) -> Vec<WeaponCard> {
        cards
            .iter()
            .filter(|c| c.place == WEAPON_IN_BAG)
            .take(tbg_world_core::MAX_ARMED)
            .cloned()
            .collect()
    }

    /// Arm the actor with the belt persistence confirmed and remember what it stored.
    pub(super) fn install(
        &mut self,
        world: &mut WorldState,
        handle: EntityHandle,
        cards: Vec<WeaponCard>,
    ) -> Result<(), tbg_world_core::WorldError> {
        world.set_arsenal(handle, cards.iter().map(armed).collect())?;
        self.saved = cards
            .iter()
            .map(|c| (c.instance, c.repairs, c.durability))
            .collect();
        self.cards = cards;
        Ok(())
    }

    /// The live wear of every carried weapon, sent ahead of a bank or workshop operation.
    pub(super) fn reports(region: &RegionState, handle: EntityHandle) -> Vec<Wear> {
        wear_of(region, handle)
            .iter()
            .map(|w| Wear {
                instance: w.instance.to_be_bytes(),
                durability: w.durability,
                repairs: w.maintenance,
            })
            .collect()
    }

    fn unsaved(&self, live: &[ArmedWeapon]) -> Vec<Wear> {
        live.iter()
            .filter(|w| {
                self.saved.iter().any(|(i, r, d)| {
                    *i == w.instance.to_be_bytes() && *r == w.maintenance && w.durability < *d
                })
            })
            .map(|w| Wear {
                instance: w.instance.to_be_bytes(),
                durability: w.durability,
                repairs: w.maintenance,
            })
            .collect()
    }

    /// True once no write is in flight and every carried weapon's wear is stored.
    pub(super) fn settled(&self, region: &RegionState, handle: EntityHandle) -> bool {
        self.flight.is_none() && self.unsaved(&wear_of(region, handle)).is_empty()
    }

    fn land(&mut self, now: Instant) {
        let Some((reports, receiver)) = &mut self.flight else {
            return;
        };
        match receiver.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(Ok(())) => {
                for wear in reports.iter() {
                    if let Some(saved) = self
                        .saved
                        .iter_mut()
                        .find(|(i, r, _)| *i == wear.instance && *r == wear.repairs)
                    {
                        saved.2 = saved.2.min(wear.durability);
                    }
                }
            }
            Ok(Err(_)) | Err(TryRecvError::Closed) => self.retry_at = Some(now + RETRY_PERIOD),
        }
        self.flight = None;
    }

    /// Settle a finished write, then start one when enough wear accumulated, a weapon broke,
    /// the character went idle, or the resident is leaving (`urgent`).
    fn sync_wear(
        &mut self,
        db: &Database,
        character: CharacterId,
        live: &[ArmedWeapon],
        urgent: bool,
        now: Instant,
    ) {
        self.land(now);
        if self.flight.is_some() || self.retry_at.is_some_and(|at| now < at) {
            return;
        }
        let reports = self.unsaved(live);
        if reports.is_empty() {
            self.worn_since = None;
            return;
        }
        let since = *self.worn_since.get_or_insert(now);
        let worn = reports.iter().any(|w| {
            w.durability == 0
                || self
                    .saved
                    .iter()
                    .find(|(i, r, _)| *i == w.instance && *r == w.repairs)
                    .is_some_and(|(_, _, d)| d.saturating_sub(w.durability) >= WEAR_BATCH)
        });
        if !(urgent || worn || now.duration_since(since) >= WEAR_IDLE) {
            return;
        }
        match db.try_record_wear(character, reports.clone()) {
            Ok(receiver) => {
                self.flight = Some((reports, receiver));
                self.retry_at = None;
                self.worn_since = None;
            }
            Err(_) => self.retry_at = Some(now + RETRY_PERIOD),
        }
    }

    /// The belt as its owner sees it: confirmed provenance, live durability and armed slot.
    fn view(&self, region: &RegionState, handle: EntityHandle) -> ArsenalView {
        let Some((live, armed)) = region.arsenal(handle).ok().flatten() else {
            return ArsenalView::default();
        };
        let weapons = live
            .iter()
            .filter_map(|w| {
                let mut card = self
                    .cards
                    .iter()
                    .find(|c| c.instance == w.instance.to_be_bytes())?
                    .clone();
                let profile = region.weapon_profile(w.weapon_id, w.upgrade)?;
                card.durability = w.durability;
                card.stats = WeaponStats {
                    damage: profile.damage_hp,
                    range_cm: u32::try_from(profile.range_cm).unwrap_or(0),
                    cooldown_ticks: profile.cooldown_ticks,
                    reload_ticks: profile.reload_ticks,
                };
                Some(card)
            })
            .collect::<Vec<_>>();
        let armed = if usize::from(armed) < weapons.len() {
            armed
        } else {
            0
        };
        ArsenalView { armed, weapons }
    }
}

impl Owner {
    /// Whether the resident's weapons are instances (else the legacy masks apply).
    pub(super) fn instanced(world: &WorldState, resident: &Resident) -> bool {
        world
            .region(resident.handle.region)
            .and_then(|r| r.arsenal(resident.handle).ok().flatten())
            .is_some()
    }

    /// Arm a resident with the carried cards a view or a reload confirmed.
    pub(super) fn install_belt(
        world: &mut WorldState,
        resident: &mut Resident,
        cards: &[WeaponCard],
    ) -> bool {
        resident
            .armory
            .install(world, resident.handle, Armory::belt(cards))
            .is_ok()
    }

    /// Per tick: record wear when due, finish belt reloads, push changed belts to owners.
    pub(super) fn sync_armories(&mut self, now: Instant, draining: bool) {
        for (&character, resident) in &mut self.residents {
            if let Some(receiver) = resident.armory.reload.as_mut() {
                match receiver.try_recv() {
                    Err(TryRecvError::Empty) => {}
                    Ok(Ok((revision, cards))) => {
                        resident.armory.reload = None;
                        if revision >= resident.carriage_revision
                            && resident
                                .armory
                                .install(&mut self.world, resident.handle, cards)
                                .is_ok()
                        {
                            resident.carriage_revision = revision;
                        }
                    }
                    Ok(Err(_)) | Err(TryRecvError::Closed) => resident.armory.reload = None,
                }
            }
            let Some(region) = self.world.region(resident.handle.region) else {
                continue;
            };
            let live = wear_of(region, resident.handle);
            // A cutover image keeps the actor's belt but not its provenance: reread it.
            if resident.armory.cards.is_empty()
                && !live.is_empty()
                && let Ok(who) = i64::try_from(character.get())
            {
                Self::reload_belt(&self.db, resident, who);
            }
            let urgent = draining || resident.retired_at.is_some() || resident.transfer.is_some();
            resident
                .armory
                .sync_wear(&self.db, character, &live, urgent, now);
            let view = resident.armory.view(region, resident.handle);
            if resident.armory.sent.as_ref() == Some(&view) {
                continue;
            }
            let Some(session) = resident.session.as_ref() else {
                continue;
            };
            if let Some(slot) = session.reserve_control()
                && session.send(ServerMsg::Arsenal(view.clone()), slot, now)
            {
                resident.armory.sent = Some(view);
            }
        }
    }

    /// Whether every resident's weapon wear is stored (a clean drain needs it).
    pub(super) fn armories_settled(&self) -> bool {
        self.residents.values().all(|r| {
            self.world
                .region(r.handle.region)
                .is_none_or(|region| r.armory.settled(region, r.handle))
        })
    }

    /// A pickup changed the bag's weapons: reread the belt once.
    pub(super) fn reload_belt(db: &Database, resident: &mut Resident, character: i64) {
        if resident.armory.reload.is_none()
            && let Ok(receiver) = db.try_belt(character)
        {
            resident.armory.reload = Some(receiver);
        }
    }
}
