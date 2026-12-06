//! Reserve reliable and storage capacity before committing a qualifying defeat.

use std::time::Duration;

use tbg_world_core::{DefeatEvent, SessionBinding, content::Catalog};
use tbg_world_protocol::{RewardCommit, RewardNotice, RewardPhase};
use tokio::sync::{OwnedSemaphorePermit, oneshot};
use tokio::time::Instant;

use crate::persistence::{Database, RewardPermit, RewardReceipt, RewardRequest, StorageError};

use super::{CloseReason, Owner, Resident, SessionState, detach};

/// Use the C015 reserved-work budget for volatile defeat entitlements.
pub(super) const MAX_PENDING_REWARDS: usize = 16;
const RETRY_DELAY: Duration = Duration::from_secs(1);
type Reply = oneshot::Receiver<Result<RewardReceipt, StorageError>>;

pub(super) struct ReservedReward {
    pub event: DefeatEvent,
    request: RewardRequest,
    permit: RewardPermit,
    pending: OwnedSemaphorePermit,
    terminal: OwnedSemaphorePermit,
}

impl ReservedReward {
    pub fn reserve(
        db: &Database,
        catalog: &Catalog,
        session: &SessionState,
        event: DefeatEvent,
    ) -> Option<Self> {
        if session.lease != event.lease {
            return None;
        }
        let (pending, terminal) = session.reserve_control_pair()?;
        let permit = db.try_reserve_reward().ok()?;
        let actor = event.lease.entity();
        let reward = catalog.reward();
        let base_delta = u64::try_from(reward.delta()).ok()?;
        let lawless = catalog.lawless_or_default();
        let pve_bps = u64::from(lawless.policy_for(event.risk).pve_reward_bps);
        let scaled_delta = base_delta.saturating_mul(pve_bps).div_ceil(10_000).max(1);
        let request = RewardRequest {
            world: actor.world,
            origin: actor.region,
            region_run: event.lifetime.region_run,
            spawn_ordinal: event.lifetime.ordinal,
            beneficiary: event.lease.character(),
            catalog_digest: catalog.digest(),
            reward_key: reward.key().to_owned(),
            currency_key: reward.currency_key().to_owned(),
            delta: scaled_delta,
        };
        Some(Self {
            event,
            request,
            permit,
            pending,
            terminal,
        })
    }
}

pub(super) struct PendingReward {
    request: RewardRequest,
    awarded_to: SessionBinding,
    terminal: Option<OwnedSemaphorePermit>,
    response: Option<Reply>,
    retry_at: Instant,
    retry_used: bool,
    uncertain: bool,
    parked: bool,
}

enum ResultState {
    Waiting,
    Committed(RewardReceipt),
    Unavailable,
}

impl PendingReward {
    fn notice(&self, phase: RewardPhase) -> RewardNotice {
        RewardNotice {
            region_run: self.request.region_run.get().to_be_bytes(),
            spawn_ordinal: self.request.spawn_ordinal.get(),
            phase,
        }
    }

    pub fn can_progress(&self) -> bool {
        !self.parked
    }

    fn poll(&mut self, db: &Database, now: Instant) -> ResultState {
        if self.parked {
            return ResultState::Waiting;
        }
        if let Some(receiver) = self.response.as_mut() {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(oneshot::error::TryRecvError::Empty) => return ResultState::Waiting,
                Err(oneshot::error::TryRecvError::Closed) => Err(StorageError::UnknownOutcome),
            };
            self.response = None;
            match result {
                Ok(receipt) if self.matches(receipt) => return ResultState::Committed(receipt),
                Ok(_) | Err(StorageError::UnknownOutcome) => self.uncertain = true,
                Err(StorageError::Unavailable | StorageError::Busy) => {}
                Err(_) => self.retry_used = true,
            }
            if self.retry_used {
                return ResultState::Unavailable;
            }
            self.retry_at = now + RETRY_DELAY;
        }
        if now >= self.retry_at {
            // C016-I03/I06. All retry fields and the defeated lifetime are immutable.
            self.retry_at = now + RETRY_DELAY;
            if let Ok(permit) = db.try_reserve_reward()
                && let Ok(response) = permit.dispatch(self.request.clone())
            {
                self.response = Some(response);
                self.retry_used = true;
            }
        }
        ResultState::Waiting
    }

    fn matches(&self, receipt: RewardReceipt) -> bool {
        receipt.region_run == self.request.region_run
            && receipt.spawn_ordinal == self.request.spawn_ordinal
            && receipt.beneficiary == self.request.beneficiary
            && receipt.delta == self.request.delta
    }

    fn publish(&mut self, resident: &Resident, phase: RewardPhase, now: Instant) -> bool {
        let Some(session) = resident.session.as_ref() else {
            return true;
        };
        let notice = self.notice(phase);
        let slot = if session.lease.binding() == self.awarded_to {
            self.terminal.take()
        } else {
            session.reserve_control()
        };
        slot.is_some_and(|slot| session.reward_notice(notice, slot, now))
    }
}

impl Owner {
    pub(super) fn dispatch_defeats(&mut self, defeats: Vec<ReservedReward>, now: Instant) {
        for ReservedReward {
            event,
            request,
            permit,
            pending,
            terminal,
        } in defeats
        {
            let awarded_to = event.lease.binding();
            let response = permit.dispatch(request.clone()).ok();
            let job = PendingReward {
                request,
                awarded_to,
                terminal: Some(terminal),
                response,
                retry_at: now + RETRY_DELAY,
                retry_used: false,
                uncertain: false,
                parked: false,
            };
            if let Some(resident) = self.residents.get_mut(&awarded_to.character())
                && let Some(session) = resident.session.as_ref()
                && session.lease.binding() == awarded_to
                && !session.reward_notice(job.notice(RewardPhase::Pending), pending, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
            self.rewards.push(job);
        }
    }

    pub(super) fn advance_rewards(&mut self, now: Instant) {
        self.rewards.retain_mut(|job| {
            let (phase, wallet) = match job.poll(&self.db, now) {
                ResultState::Waiting => return true,
                ResultState::Committed(receipt) => {
                    self.health.rewards_committed = self.health.rewards_committed.saturating_add(1);
                    (
                        RewardPhase::Committed(RewardCommit {
                            delta: receipt.delta,
                            balance_before: receipt.previous.balance,
                            balance_after: receipt.settled.balance,
                            revision_before: receipt.previous.revision,
                            revision_after: receipt.settled.revision,
                        }),
                        Some(receipt.current),
                    )
                }
                ResultState::Unavailable => {
                    self.health.rewards_unavailable =
                        self.health.rewards_unavailable.saturating_add(1);
                    job.parked = job.uncertain;
                    (RewardPhase::Unavailable, None)
                }
            };
            if let Some(resident) = self.residents.get_mut(&job.request.beneficiary) {
                if let Some(wallet) = wallet
                    && wallet.revision > resident.wallet.revision
                {
                    resident.wallet = wallet;
                }
                if !job.publish(resident, phase, now) {
                    // A later admission reads the committed wallet even when
                    // the original control channel cannot carry its receipt.
                    detach(&mut self.world, resident, now, CloseReason::Detached);
                }
            }
            job.parked
        });
    }
}
