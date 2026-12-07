//! Admit the nearby owner's operations in order and reconcile committed carriage on the live actor.
use super::{
    CloseReason, Owner,
    armory::Armory,
    detach,
    hunting::GroundState,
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
    /// ADR-0067: the committed operation feeds bank objectives.
    action: VaultAction,
}
impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground): (Option<&RegionState>, &GroundState),
        revision: u64,
        action: VaultAction,
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        let Some(region) = region.filter(|r| r.vault_in_reach(session.lease)) else {
            return Err((input, ResultCode::RuleRejected));
        };
        // ECO06 / ADR-0063: wanted offenders (Fugitive and Bandit) may withdraw from the vault
        // but cannot deposit into it.
        let wanted = region
            .standing(session.lease.entity())
            .is_ok_and(|s| s.reputation.is_wanted());
        let deposit = matches!(
            action,
            VaultAction::DepositWeapon(_)
                | VaultAction::DepositCoins(_)
                | VaultAction::DepositItem(_)
        );
        if wanted && deposit {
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
            epoch: session.ground_epoch(),
            weapons: 0,
            revision,
            action,
            // ECO04: wear first, so a stored weapon keeps what it lost in the field.
            wear: Armory::reports(region, session.lease.entity()),
            hunting: ground.hunting.clone(),
        };
        match db.try_vault(request) {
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
    pub(super) fn finish_vaults(&mut self, now: Instant) {
        for (&character, resident) in &mut self.residents {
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
            // ECO04: the bank's cards are the belt; a schema without instances keeps masks.
            let current = view.revision >= resident.carriage_revision;
            let installed = !current
                || if Self::instanced(&self.world, resident) {
                    Self::install_belt(&mut self.world, resident, &view.weapons)
                } else {
                    self.world
                        .set_carried_weapons(resident.handle, view.carried_weapons)
                        .is_ok()
                };
            if !installed {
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
            if view.result == VaultResult::Applied {
                let region = Some(resident.handle.region);
                for (kind, target, qty) in super::chronicles::vault_events(pending.action) {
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
