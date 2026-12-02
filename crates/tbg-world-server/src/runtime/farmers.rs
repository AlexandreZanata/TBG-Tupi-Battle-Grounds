//! Fence private barter proposals by the live lease and settle their reserved reply slots.
use super::{
    CloseReason, Owner, detach,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{Database, StorageError, farmers::Request};
use tbg_world_core::content::FarmerDefinition;
use tbg_world_protocol::{FarmNotice, ResultCode};
use tokio::{
    sync::{OwnedSemaphorePermit, oneshot},
    time::Instant,
};

pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    receiver: oneshot::Receiver<Result<FarmNotice, StorageError>>,
}
impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        farm: (u8, u8, u64),
        role: Option<&FarmerDefinition>,
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        let Some(role) = role else {
            return Err((input, ResultCode::RuleRejected));
        };
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        let Ok(character) = i64::try_from(session.lease.character().get()) else {
            return Err((input, ResultCode::InvalidIntent));
        };
        let (farmer, operation, revision) = farm;
        let request = Request {
            character,
            farmer,
            operation,
            revision,
            give: role.give,
            take: role.take,
        };
        match db.try_farmer(request) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                receiver,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}
impl Owner {
    pub(super) fn finish_farmers(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            let Some(p) = resident.farm.as_mut() else {
                continue;
            };
            let result = match p.receiver.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => continue,
                Ok(Ok(notice)) => Some(notice),
                _ => None,
            };
            let Some(p) = resident.farm.take() else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if p.input.session != session.lease.binding() {
                continue;
            }
            let code = match result {
                Some(n) if n.result <= 2 => ResultCode::Accepted,
                Some(_) => ResultCode::RuleRejected,
                None => ResultCode::Busy,
            };
            let sent = result.is_none_or(|n| session.farm_notice(n, p.slot, now));
            if !sent || !session.resolve(p.input, Operation::Resolve(code), code, now) {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }
}
