//! ECO02: admit a merchant request only at a counter the living character reaches now, resolve
//! the merchant bound to that counter, and deliver the private result to the requester.
use super::{
    CloseReason, Owner, detach,
    hunting::GroundState,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{
    Database, StorageError, Wallet,
    market::{Counter, Request},
};
use tbg_world_core::RegionState;
use tbg_world_protocol::{MarketAction, MarketResult, MarketView, ResultCode, ServerMsg};
use tokio::{
    sync::{OwnedSemaphorePermit, oneshot},
    time::Instant,
};

pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    receiver: oneshot::Receiver<Result<MarketView, StorageError>>,
    /// ADR-0067: the committed receipt feeds trade objectives.
    action: MarketAction,
}

/// The merchant bound to the counter in reach, and what that counter offers now.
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
    let merchant = ground.hunting.catalog.shops.values().find(|shop| {
        shop.region_id == region.definition().key()
            && shop
                .merchant
                .as_ref()
                .is_some_and(|m| m.service_id == service.id)
    })?;
    let counter = Counter {
        buy: service.offers("buy"),
        sell: service.offers("sell"),
        barter: service.offers("barter"),
        orders: service.offers("orders"),
    };
    (counter.buy || counter.sell || counter.barter || counter.orders)
        .then(|| (merchant.id.clone(), counter))
}

impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground): (Option<&RegionState>, &GroundState),
        (revision, prices, action): (u64, u32, MarketAction),
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        // A panel opened earlier grants nothing: reach is checked again for every request.
        let Some((merchant, counter)) = region.and_then(|r| resolve(r, session, ground)) else {
            return Err((input, ResultCode::RuleRejected));
        };
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        let Ok(character) = i64::try_from(session.lease.character().get()) else {
            return Err((input, ResultCode::InvalidIntent));
        };
        let request = Request {
            character,
            epoch: session.ground_epoch(),
            hunting: ground.hunting.clone(),
            merchant,
            counter,
            revision,
            prices,
            action,
        };
        match db.try_market(request) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                receiver,
                action,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

impl Owner {
    pub(super) fn finish_markets(&mut self, now: Instant) {
        for (&character, resident) in &mut self.residents {
            let Some(pending) = resident.market.as_mut() else {
                continue;
            };
            let completed = match pending.receiver.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => continue,
                Ok(Ok(view)) => Some(view),
                _ => None,
            };
            let Some(pending) = resident.market.take() else {
                continue;
            };
            let Some(view) = completed else {
                // The outcome may have committed: reauthentication reloads the durable state
                // and the client asks the same revision again, which replays its receipt.
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            };
            if view.wallet_revision >= resident.wallet.revision {
                resident.wallet = Wallet {
                    balance: view.wallet,
                    revision: view.wallet_revision,
                };
            }
            if view.result == MarketResult::Applied {
                let region = Some(resident.handle.region);
                for (kind, target, qty) in super::chronicles::market_events(pending.action, &view) {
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
                MarketResult::Ready | MarketResult::Applied => ResultCode::Accepted,
                MarketResult::Stale | MarketResult::OfferChanged => ResultCode::StaleView,
                _ => ResultCode::RuleRejected,
            };
            if !session.send(ServerMsg::Market(view), pending.slot, now)
                || !session.resolve(pending.input, Operation::Resolve(code), code, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }
}
