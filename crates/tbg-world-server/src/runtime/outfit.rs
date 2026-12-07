//! ADR-0056 the explorer's outfit on a resident: admit a change only where the outfit may
//! change, install the pieces persistence confirmed into the actor (before life at a login),
//! show the owner every worn and wearable piece with live wear, the totals and the walking
//! step, and reread the outfit after the outfitter worked on it or a session attached. Wear of
//! worn pieces is recorded with the weapons' (armory.rs).
use tbg_world_core::{
    DEFAULT_HUMAN_HP, EntityHandle, RegionState, WearModifiers, WorldState, WornPiece,
    outfit_totals, walking_step,
};
use tbg_world_protocol::{
    MAX_WEAR_CARDS, OutfitAction, OutfitResult, OutfitView, ResultCode, ServerMsg, WEAR_IN_BAG,
    WEAR_WORN, WearCard, WearMods,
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
    outfit::{self, Outcome, Request},
};

type Received = oneshot::Receiver<Result<Outcome, StorageError>>;

/// An outfit request waiting for PostgreSQL.
pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    receiver: Received,
}

/// A resident's outfit: the request in flight, a reread, and whether the owner still needs
/// the view a reread produced.
#[derive(Default)]
pub(crate) struct OutfitState {
    pub(super) pending: Option<Pending>,
    reload: Option<Received>,
    unsent: Option<Outcome>,
}

/// The worn pieces of a view as the actor wears them.
pub(super) fn pieces(cards: &[WearCard], hunting: &Hunting) -> Vec<WornPiece> {
    cards
        .iter()
        .filter(|c| c.place == WEAR_WORN)
        .filter_map(|card| {
            let (_, wear) = outfit::wear_def(&hunting.catalog, &card.item_id)?;
            Some(WornPiece {
                instance: u128::from_be_bytes(card.instance),
                slot: card.slot,
                visual: wear.visual,
                dye: card.dye,
                modifiers: WearModifiers {
                    hp: card.mods.hp,
                    defense: card.mods.defense,
                    speed_bps: card.mods.speed_bps,
                },
                durability: card.durability,
                max_durability: card.max_durability,
                maintenance: card.repairs,
            })
        })
        .collect()
}

/// Every worn piece (live durability) and the bag's wearables, the totals inside the limits,
/// and the walking step they give.
fn view(
    region: &RegionState,
    handle: EntityHandle,
    base_step: i32,
    (epoch, outcome): (u64, &Outcome),
) -> Option<OutfitView> {
    let (_, live) = region.outfit(handle).ok()?;
    let current = |card: &WearCard| {
        let mut card = card.clone();
        let worn = live
            .iter()
            .find(|p| p.instance.to_be_bytes() == card.instance && p.maintenance == card.repairs);
        if let Some(worn) = worn.filter(|_| card.place == WEAR_WORN) {
            card.durability = card.durability.min(worn.durability);
        }
        card
    };
    let worn: Vec<WearCard> = outcome
        .cards
        .iter()
        .filter(|c| c.place == WEAR_WORN)
        .map(current)
        .collect();
    let totals = outfit_totals(&live);
    let bag = worn.iter().map(|c| c.mods.bag).sum::<u8>();
    Some(OutfitView {
        epoch,
        revision: outcome.revision,
        result: outcome.result,
        bag: outcome
            .cards
            .iter()
            .filter(|c| c.place == WEAR_IN_BAG)
            .take(MAX_WEAR_CARDS)
            .cloned()
            .collect(),
        worn,
        totals: WearMods {
            hp: i16::try_from(totals.hp).unwrap_or(i16::MAX),
            defense: i16::try_from(totals.defense).unwrap_or(i16::MAX),
            speed_bps: totals.speed_bps,
            bag,
        },
        base_hp: DEFAULT_HUMAN_HP,
        base_step_cm: u8::try_from(base_step).ok()?,
        step_cm: u8::try_from(walking_step(base_step, totals.speed_bps)).ok()?,
        capacity: outcome.capacity,
    })
}

impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground, dyes): (Option<&RegionState>, &GroundState, u8),
        (revision, action): (u64, OutfitAction),
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        // An open screen grants nothing: every change checks the explorer's state again.
        let allowed = region.is_some_and(|r| r.outfit_access(session.lease));
        if !allowed && action != OutfitAction::Inspect {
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
            allowed,
            dyes,
        };
        match db.try_outfit(request) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                receiver,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

fn install(
    world: &mut WorldState,
    resident: &mut Resident,
    outcome: &Outcome,
    hunting: &Hunting,
) -> bool {
    let worn = pieces(&outcome.cards, hunting);
    resident.armory.remember_outfit(&worn);
    world
        .set_outfit(resident.handle, worn, outcome.attire)
        .is_ok()
}

impl Owner {
    fn base_step(&self) -> i32 {
        self.catalog.mount().rider().step_cm()
    }

    /// The shared dye table's size (natural included).
    pub(super) fn dye_count(&self) -> u8 {
        self.catalog.appearance().map_or(1, |a| a.dye_count())
    }

    /// ADR-0056: wear the outfit a login read, before the stored life is installed.
    pub(super) fn install_spawned_outfit(
        &mut self,
        character: tbg_world_core::CharacterId,
        (attire, cards): (u32, Vec<WearCard>),
    ) -> bool {
        let Some(resident) = self.residents.get_mut(&character) else {
            return false;
        };
        let worn = pieces(
            &outfit::with_catalog(cards, &self.ground.hunting),
            &self.ground.hunting,
        );
        resident.armory.remember_outfit(&worn);
        self.world.set_outfit(resident.handle, worn, attire).is_ok()
    }

    /// Reread a resident's outfit once (after the outfitter changed a piece, or a session
    /// attached); the owner receives the view it produces.
    pub(super) fn reload_outfit(
        db: &Database,
        ground: &GroundState,
        resident: &mut Resident,
        character: i64,
    ) {
        if resident.outfit.reload.is_some() {
            return;
        }
        let request = Request {
            character,
            hunting: ground.hunting.clone(),
            revision: 0,
            action: OutfitAction::Inspect,
            wear: Vec::new(),
            allowed: false,
            dyes: 0,
        };
        if let Ok(receiver) = db.try_outfit(request) {
            resident.outfit.reload = Some(receiver);
        }
    }

    pub(super) fn finish_outfits(&mut self, now: Instant) {
        let base_step = self.base_step();
        let hunting = &self.ground.hunting;
        for (&character, resident) in &mut self.residents {
            reread(&mut self.world, resident, hunting);
            push(&self.world, resident, base_step, now);
            if finish_request(&mut self.world, resident, (hunting, base_step), now) {
                // ADR-0067: committed wardrobe changes count toward wildcard `equip_item`.
                let region = Some(resident.handle.region);
                self.chronicles.emit_kind(
                    character,
                    tbg_world_backend::content::QuestObjectiveKind::EquipItem,
                    tbg_world_backend::quests::ANY,
                    1,
                    region,
                );
            }
        }
    }
}

fn reread(world: &mut WorldState, resident: &mut Resident, hunting: &Hunting) {
    let Some(receiver) = resident.outfit.reload.as_mut() else {
        return;
    };
    match receiver.try_recv() {
        Err(TryRecvError::Empty) => {}
        Ok(Ok(outcome)) => {
            resident.outfit.reload = None;
            if install(world, resident, &outcome, hunting) {
                resident.outfit.unsent = Some(outcome);
            }
        }
        Ok(Err(_)) | Err(TryRecvError::Closed) => resident.outfit.reload = None,
    }
}

/// The view a reread produced, once a control slot is free.
fn push(world: &WorldState, resident: &mut Resident, base_step: i32, now: Instant) {
    let (Some(session), Some(outcome)) = (resident.session.as_ref(), &resident.outfit.unsent)
    else {
        return;
    };
    let Some(slot) = session.reserve_control() else {
        return;
    };
    let shown = world.region(resident.handle.region).and_then(|region| {
        view(
            region,
            resident.handle,
            base_step,
            (session.ground_epoch(), outcome),
        )
    });
    if let Some(shown) = shown
        && session.send(ServerMsg::Outfit(shown), slot, now)
    {
        resident.outfit.unsent = None;
    }
}

/// Returns whether a committed change was applied (`OutfitResult::Applied`).
fn finish_request(
    world: &mut WorldState,
    resident: &mut Resident,
    (hunting, base_step): (&Hunting, i32),
    now: Instant,
) -> bool {
    let Some(pending) = resident.outfit.pending.as_mut() else {
        return false;
    };
    let completed = match pending.receiver.try_recv() {
        Err(TryRecvError::Empty) => return false,
        Ok(Ok(outcome)) => Some(outcome),
        _ => None,
    };
    let Some(pending) = resident.outfit.pending.take() else {
        return false;
    };
    // The outcome may have committed: the client inspects again after reconnecting.
    let Some(outcome) = completed.filter(|o| install(world, resident, o, hunting)) else {
        detach(world, resident, now, CloseReason::Detached);
        return false;
    };
    let applied = outcome.result == OutfitResult::Applied;
    let Some(session) = resident.session.as_mut() else {
        return applied;
    };
    if pending.input.session != session.lease.binding() {
        return applied;
    }
    let shown = world.region(resident.handle.region).and_then(|region| {
        view(
            region,
            resident.handle,
            base_step,
            (session.ground_epoch(), &outcome),
        )
    });
    let Some(shown) = shown else {
        detach(world, resident, now, CloseReason::Detached);
        return applied;
    };
    let code = match outcome.result {
        OutfitResult::Ready | OutfitResult::Applied => ResultCode::Accepted,
        OutfitResult::Stale | OutfitResult::Conflict => ResultCode::StaleView,
        _ => ResultCode::RuleRejected,
    };
    if !session.send(ServerMsg::Outfit(shown), pending.slot, now)
        || !session.resolve(pending.input, Operation::Resolve(code), code, now)
    {
        detach(world, resident, now, CloseReason::Detached);
    }
    applied
}
