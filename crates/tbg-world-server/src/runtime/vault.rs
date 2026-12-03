//! Admit the nearby owner's operations in order and reconcile committed carriage on the live actor.
use super::{
    CloseReason, Owner, detach,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{Database, StorageError, Wallet, vault::Request};
use tbg_world_core::RegionState;
use tbg_world_protocol::{ResultCode, ServerMsg, VaultAction, VaultResult, VaultView};
use tokio::{
    sync::{OwnedSemaphorePermit, oneshot},
    time::Instant,
};

pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    receiver: oneshot::Receiver<Result<VaultView, StorageError>>,
}
impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        region: Option<&RegionState>,
        revision: u64,
        action: VaultAction,
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        let Some(region) = region.filter(|r| r.vault_in_reach(session.lease)) else {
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
            weapons: region.entitled_weapon_mask(session.lease.entity()),
            revision,
            action,
        };
        match db.try_vault(request) {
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
    pub(super) fn finish_vaults(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            let Some(pending) = resident.vault.as_mut() else {
                continue;
            };
            let completed = match pending.receiver.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => continue,
                Ok(Ok(view)) => Some(view),
                _ => None,
            };
            let Some(pending) = resident.vault.take() else {
                continue;
            };
            let Some(view) = completed else {
                // A transport failure can follow a successful COMMIT. Reauthentication
                // reloads the durable carriage before the next gameplay command.
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            };
            if view.revision >= resident.carriage_revision
                && self
                    .world
                    .set_carried_weapons(resident.handle, view.carried_weapons)
                    .is_err()
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            }
            resident.carriage_revision = resident.carriage_revision.max(view.revision);
            if view.wallet_revision >= resident.wallet.revision {
                resident.wallet = Wallet {
                    balance: view.wallet,
                    revision: view.wallet_revision,
                };
            }
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if pending.input.session != session.lease.binding() {
                continue;
            }
            let code = match view.result {
                VaultResult::Ready | VaultResult::Applied => ResultCode::Accepted,
                VaultResult::Stale => ResultCode::StaleView,
                VaultResult::Rejected => ResultCode::RuleRejected,
            };
            if !session.send(ServerMsg::Vault(view), pending.slot, now)
                || !session.resolve(pending.input, Operation::Resolve(code), code, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }
}
