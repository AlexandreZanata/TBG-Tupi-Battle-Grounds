//! ECO03: admit a crafting request only at a station the living character reaches now, read
//! receipts and history from anywhere, and deliver the private result to the requester.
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
}

/// The station bound to the counter in reach, and which crafting tabs that counter opens.
fn resolve(
    region: &RegionState,
    session: &SessionState,
    ground: &GroundState,
) -> Option<(String, Counter)> {
    let service = region.counter_in_reach(session.lease)?;
    let station = ground.hunting.catalog.stations.values().find(|s| {
        s.region_id == region.definition().key() && s.service_id.as_deref() == Some(&service.id)
    })?;
    let counter = Counter {
        refine: service.offers("refine"),
        components: service.offers("components"),
        weapons: service.offers("craft"),
        upgrade: service.offers("upgrade"),
        repair: service.offers("repair"),
    };
    (counter.refine || counter.components || service.offers("recipes") || counter.armory())
        .then(|| (station.id.clone(), counter))
}

impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground): (Option<&RegionState>, &GroundState),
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
        };
        match db.try_workshop(request) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                receiver,
                armory: counter.armory(),
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

impl Owner {
    pub(super) fn finish_workshops(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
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
