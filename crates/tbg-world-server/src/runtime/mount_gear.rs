//! ECO05 mount gear on a resident: admit a stable request only where gear may change, install
//! the pieces persistence confirmed into the actor, show the owner every dinosaur's loadout
//! with its natural stats and anatomical fit, and reread the gear after the mount artisan
//! worked on it. Wear of installed pieces is recorded with the weapons' (armory.rs).
use std::collections::BTreeMap;

use tbg_world_core::{
    EntityHandle, GearModifiers, GearPiece, RegionState, WorldState,
    content::{Catalog, ContentId, DefinitionKind},
};
use tbg_world_protocol::{
    GEAR_IN_BAG, GEAR_INSTALLED, GearAction, GearCard, GearResult, GearView, MAX_GEAR_CARDS,
    MAX_STABLE_ROWS, MountLoadout, NaturalStats, ResultCode, ServerMsg,
};
use tokio::sync::{
    OwnedSemaphorePermit,
    oneshot::{self, error::TryRecvError},
};
use tokio::time::Instant;

use super::{
    CloseReason, Owner, Resident,
    armory::Armory,
    detach,
    hunting::GroundState,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{
    Database, StorageError,
    ground::rules::Hunting,
    mount_gear::{self, Outcome, Request},
};

type Received = oneshot::Receiver<Result<Outcome, StorageError>>;

/// A stable request waiting for PostgreSQL.
pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    receiver: Received,
}

/// A resident's gear: the request in flight and a reread after the artisan or a cutover.
#[derive(Default)]
pub(crate) struct GearState {
    pub(super) pending: Option<Pending>,
    reload: Option<Received>,
}

/// The installed pieces of a view as the actor wears them, by dinosaur.
pub(super) fn pieces(cards: &[GearCard]) -> BTreeMap<u64, Vec<GearPiece>> {
    let mut map: BTreeMap<u64, Vec<GearPiece>> = BTreeMap::new();
    for card in cards.iter().filter(|c| c.place == GEAR_INSTALLED) {
        map.entry(card.mount).or_default().push(GearPiece {
            instance: u128::from_be_bytes(card.instance),
            slot: card.slot,
            visual: card.visual,
            modifiers: GearModifiers {
                hp: card.mods.hp,
                damage: card.mods.damage,
                defense: card.mods.defense,
                speed_bps: card.mods.speed_bps,
            },
            durability: card.durability,
            max_durability: card.max_durability,
            maintenance: card.repairs,
        });
    }
    map
}

/// Every owned dinosaur with what it wears (live durability) and the bag's pieces, each
/// marked with the dinosaurs it fits.
fn view(
    region: &RegionState,
    handle: EntityHandle,
    (catalog, hunting): (&Catalog, &Hunting),
    (epoch, outcome): (u64, &Outcome),
) -> Option<GearView> {
    let owned = region.owned_mounts(handle).ok()?;
    let live = region.mount_gear(handle).ok()?;
    let coats: Vec<(&str, u64, u16, NaturalStats)> = owned
        .iter()
        .filter_map(|v| {
            let mount_ref = catalog.content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key: &v.mount_key,
            })?;
            let natural = NaturalStats {
                max_hp: v.natural.max_hp,
                damage: v.natural.damage,
                defense: v.natural.defense,
                step_cm: u8::try_from(v.natural.step_cm).ok()?,
            };
            Some((
                v.mount_key.as_str(),
                v.individual.instance,
                mount_ref,
                natural,
            ))
        })
        .take(MAX_STABLE_ROWS)
        .collect();
    let fitted = |card: &GearCard| {
        let mut card = card.clone();
        card.fits = mount_gear::gear_def(&hunting.catalog, &card.item_id).map_or(0, |def| {
            coats
                .iter()
                .enumerate()
                .filter(|(_, (coat, ..))| mount_gear::fits(&hunting.catalog, def, coat))
                .fold(0, |bits, (i, _)| bits | (1u32 << i))
        });
        let worn = live
            .get(&card.mount)
            .and_then(|p| p.iter().find(|p| p.instance.to_be_bytes() == card.instance));
        if let Some(worn) = worn.filter(|w| w.maintenance == card.repairs) {
            card.durability = card.durability.min(worn.durability);
        }
        card
    };
    let mounts = coats
        .iter()
        .map(|(_, instance, mount_ref, natural)| MountLoadout {
            instance: *instance,
            mount_ref: *mount_ref,
            natural: *natural,
            pieces: outcome
                .cards
                .iter()
                .filter(|c| c.place == GEAR_INSTALLED && c.mount == *instance)
                .map(fitted)
                .collect(),
        })
        .collect();
    let bag = outcome
        .cards
        .iter()
        .filter(|c| c.place == GEAR_IN_BAG)
        .take(MAX_GEAR_CARDS)
        .map(fitted)
        .collect();
    Some(GearView {
        epoch,
        revision: outcome.revision,
        result: outcome.result,
        mounts,
        bag,
    })
}

impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground): (Option<&RegionState>, &GroundState),
        (revision, action): (u64, GearAction),
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        // An open panel grants nothing: every change checks the stable's reach again.
        let access = region.and_then(|r| r.gear_access(session.lease));
        if access.is_none() && action != GearAction::Inspect {
            return Err((input, ResultCode::RuleRejected));
        }
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        let Ok(character) = i64::try_from(session.lease.character().get()) else {
            return Err((input, ResultCode::InvalidIntent));
        };
        let request = Request {
            character,
            hunting: ground.hunting.clone(),
            revision,
            action,
            wear: region.map_or_else(Vec::new, |r| Armory::reports(r, session.lease.entity())),
            ridden: access.flatten(),
        };
        match db.try_mount_gear(request) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                receiver,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

fn install(world: &mut WorldState, resident: &mut Resident, outcome: &Outcome) -> bool {
    let worn = pieces(&outcome.cards);
    resident.armory.remember_gear(&worn);
    world.set_mount_gear(resident.handle, worn, false).is_ok()
}

impl Owner {
    /// ECO05: wear the installed gear a login read, keeping the explorer's share of HP.
    pub(super) fn install_spawned_gear(
        &mut self,
        character: tbg_world_core::CharacterId,
        cards: Vec<GearCard>,
    ) -> bool {
        let Some(resident) = self.residents.get_mut(&character) else {
            return false;
        };
        let worn = pieces(&mount_gear::with_catalog(cards, &self.ground.hunting));
        resident.armory.remember_gear(&worn);
        self.world
            .set_mount_gear(resident.handle, worn, true)
            .is_ok()
    }

    /// Reread a resident's gear once (after the artisan changed a piece, or a cutover).
    pub(super) fn reload_gear(
        db: &Database,
        ground: &GroundState,
        resident: &mut Resident,
        character: i64,
    ) {
        if resident.gear.reload.is_some() {
            return;
        }
        let request = Request {
            character,
            hunting: ground.hunting.clone(),
            revision: 0,
            action: GearAction::Inspect,
            wear: Vec::new(),
            ridden: None,
        };
        if let Ok(receiver) = db.try_mount_gear(request) {
            resident.gear.reload = Some(receiver);
        }
    }

    pub(super) fn finish_gear(&mut self, now: Instant) {
        for (&character, resident) in &mut self.residents {
            if let Some(receiver) = resident.gear.reload.as_mut() {
                match receiver.try_recv() {
                    Err(TryRecvError::Empty) => {}
                    Ok(Ok(outcome)) => {
                        resident.gear.reload = None;
                        let _ = install(&mut self.world, resident, &outcome);
                    }
                    Ok(Err(_)) | Err(TryRecvError::Closed) => resident.gear.reload = None,
                }
            }
            let Some(pending) = resident.gear.pending.as_mut() else {
                continue;
            };
            let completed = match pending.receiver.try_recv() {
                Err(TryRecvError::Empty) => continue,
                Ok(Ok(outcome)) => Some(outcome),
                _ => None,
            };
            let Some(pending) = resident.gear.pending.take() else {
                continue;
            };
            // The outcome may have committed: the client inspects again after reconnecting.
            let Some(outcome) = completed.filter(|o| install(&mut self.world, resident, o)) else {
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            };
            // ADR-0067: committed gear work counts toward wildcard `equip_item` objectives.
            if outcome.result == GearResult::Applied {
                let region = Some(resident.handle.region);
                self.chronicles.emit_kind(
                    character,
                    tbg_world_backend::content::QuestObjectiveKind::EquipItem,
                    tbg_world_backend::quests::ANY,
                    1,
                    region,
                );
            }
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if pending.input.session != session.lease.binding() {
                continue;
            }
            let shown = self
                .world
                .region(resident.handle.region)
                .and_then(|region| {
                    view(
                        region,
                        resident.handle,
                        (&self.catalog, &self.ground.hunting),
                        (session.ground_epoch(), &outcome),
                    )
                });
            let Some(shown) = shown else {
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            };
            let code = match outcome.result {
                GearResult::Ready | GearResult::Applied => ResultCode::Accepted,
                GearResult::Stale | GearResult::Conflict => ResultCode::StaleView,
                _ => ResultCode::RuleRejected,
            };
            if !session.send(ServerMsg::Gear(shown), pending.slot, now)
                || !session.resolve(pending.input, Operation::Resolve(code), code, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }
}
