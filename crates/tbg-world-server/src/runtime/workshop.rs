//! ECO03: admit a crafting request only at a station the living character reaches now, read
//! receipts and history from anywhere, and deliver the private result to the requester.
//! ADR-0056: work at the outfitter changes pieces the explorer may wear, so the actor rereads
//! its outfit after it.
use super::{
    CloseReason, Owner,
    armory::Armory,
    detach,
    hunting::GroundState,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{
    Database, StorageError, Wallet,
    workshop::{Counter, Request},
};
use tbg_world_core::RegionState;
use tbg_world_protocol::{CraftAction, CraftResult, CraftView, ResultCode, ServerMsg};
use tokio::{
    sync::{OwnedSemaphorePermit, oneshot},
    time::Instant,
};

pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    receiver: oneshot::Receiver<Result<CraftView, StorageError>>,
    /// ECO04: an armoury view carries the belt the authority arms.
    armory: bool,
    /// ECO05: work at the mount artisan changes installed gear the actor wears.
    artisan: bool,
    /// ADR-0056: work at the outfitter changes pieces the explorer wears.
    outfitter: bool,
    /// ADR-0067: the committed receipt feeds crafting objectives.
    action: CraftAction,
}

/// Every dinosaur coat the rig map names, with its public ordinal (the coats a gear recipe
/// fits).
pub(super) fn coats(
    catalog: &tbg_world_core::content::Catalog,
    ground: &GroundState,
) -> Vec<(String, u16)> {
    ground
        .hunting
        .catalog
        .mount_rigs
        .keys()
        .filter_map(|key| {
            let ordinal = catalog.content_ref(tbg_world_core::content::ContentId {
                kind: tbg_world_core::content::DefinitionKind::Mount,
                key,
            })?;
            Some((key.clone(), ordinal))
        })
        .collect()
}

/// The station bound to the counter in reach, and which crafting tabs that counter opens.
fn resolve(
    region: &RegionState,
    session: &SessionState,
    ground: &GroundState,
) -> Option<(String, Counter)> {
    let service = region.counter_in_reach(session.lease)?;
    // ECO06: the counter's declared reputations decide who it serves.
    let reputation = region.standing(session.lease.entity()).ok()?.reputation;
    if !service.admits(reputation) {
        return None;
    }
    let station = ground.hunting.catalog.stations.values().find(|s| {
        s.region_id == region.definition().key() && s.service_id.as_deref() == Some(&service.id)
    })?;
    // ECO05: a counter offering gear is a mount artisan: it crafts saddles and armor.
    let artisan = service.offers("gear");
    // ADR-0056: a counter with a fitting room is an outfitter: it crafts the explorer's wear.
    let outfitter = service.offers("fitting");
    let craft = service.offers("craft");
    let counter = Counter {
        refine: service.offers("refine"),
        components: service.offers("components"),
        weapons: craft && !artisan && !outfitter,
        upgrade: service.offers("upgrade"),
        repair: service.offers("repair"),
        artisan,
        gear: craft && artisan,
        outfitter,
        wear: craft && outfitter,
    };
    let open = counter.refine
        || counter.components
        || service.offers("recipes")
        || counter.armory()
        || artisan
        || outfitter;
    open.then(|| (station.id.clone(), counter))
}

impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground, coats): (Option<&RegionState>, &GroundState, Vec<(String, u16)>),
        (revision, catalog, action): (u64, u32, CraftAction),
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        // An open panel grants nothing: reach is checked again for every request that works.
        let at = region.and_then(|r| resolve(r, session, ground));
        let anywhere = matches!(
            action,
            CraftAction::History { .. } | CraftAction::Receipt { .. }
        );
        if at.is_none() && !anywhere {
            return Err((input, ResultCode::RuleRejected));
        }
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        let Ok(character) = i64::try_from(session.lease.character().get()) else {
            return Err((input, ResultCode::InvalidIntent));
        };
        let (station, counter) = at.map_or((None, Counter::default()), |(s, c)| (Some(s), c));
        let request = Request {
            character,
            epoch: session.ground_epoch(),
            hunting: ground.hunting.clone(),
            station,
            counter,
            revision,
            catalog,
            action,
            wear: region.map_or_else(Vec::new, |r| Armory::reports(r, session.lease.entity())),
            coats,
        };
        match db.try_workshop(request) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                receiver,
                armory: counter.armory(),
                artisan: counter.artisan,
                outfitter: counter.outfitter,
                action,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

impl Owner {
    pub(super) fn finish_workshops(&mut self, now: Instant) {
        for (&character, resident) in &mut self.residents {
            let Some(pending) = resident.workshop.as_mut() else {
                continue;
            };
            let completed = match pending.receiver.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => continue,
                Ok(Ok(view)) => Some(view),
                _ => None,
            };
            let Some(pending) = resident.workshop.take() else {
                continue;
            };
            let Some(view) = completed else {
                // The outcome may have committed: after reauthentication the client asks for
                // the same revision's receipt instead of crafting again.
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            };
            if view.wallet_revision >= resident.wallet.revision {
                resident.wallet = Wallet {
                    balance: view.wallet,
                    revision: view.wallet_revision,
                };
            }
            // ECO04: a crafted, upgraded or repaired weapon arms the actor at once.
            if pending.armory && !view.station.is_empty() {
                let belt: Vec<_> = view.services.iter().map(|o| o.weapon.clone()).collect();
                if !Self::install_belt(&mut self.world, resident, &belt) {
                    detach(&mut self.world, resident, now, CloseReason::Detached);
                    continue;
                }
            }
            // ECO05: an upgraded or repaired piece may be installed: the actor rereads its gear.
            if pending.artisan
                && view.result == CraftResult::Applied
                && let Ok(who) = i64::try_from(character.get())
            {
                Self::reload_gear(&self.db, &self.ground, resident, who);
            }
            if pending.outfitter
                && view.result == CraftResult::Applied
                && let Ok(who) = i64::try_from(character.get())
            {
                Self::reload_outfit(&self.db, &self.ground, resident, who);
            }
            if view.result == CraftResult::Applied {
                let region = Some(resident.handle.region);
                let events = super::chronicles::workshop_events(
                    self.chronicles.catalog(),
                    pending.action,
                    &view,
                );
                for (kind, target, qty) in events {
                    self.chronicles
                        .emit_kind(character, kind, &target, qty, region);
                }
            }
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if pending.input.session != session.lease.binding() {
                continue;
            }
            let code = match view.result {
                CraftResult::Ready | CraftResult::Applied => ResultCode::Accepted,
                CraftResult::Stale | CraftResult::RecipeChanged => ResultCode::StaleView,
                _ => ResultCode::RuleRejected,
            };
            if !session.send(ServerMsg::Workshop(view), pending.slot, now)
                || !session.resolve(pending.input, Operation::Resolve(code), code, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }
}
