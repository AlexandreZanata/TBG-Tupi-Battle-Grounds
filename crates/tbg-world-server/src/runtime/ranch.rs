//! ADR-0052: admit a ranch request only at a ranch counter the living character reaches now,
//! deliver the buyer's private result, admit a bought individual to the live roster, and keep
//! every visitor of the ranch's region on the current public stock board. Restock and every
//! read run on the identity workers, never in the tick.
use super::{
    CloseReason, Owner, Resident, detach,
    hunting::GroundState,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{
    Database, StorageError, Wallet,
    ranch::{Outcome, Request},
};
use std::time::Duration;
use tbg_world_core::RegionState;
use tbg_world_protocol::{RanchAction, RanchBoard, RanchResult, ResultCode, ServerMsg};
use tokio::{
    sync::{OwnedSemaphorePermit, oneshot},
    time::Instant,
};

/// How often the authority asks the workers to restock and reread the board.
const REFRESH_PERIOD: Duration = Duration::from_secs(60);

pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    receiver: oneshot::Receiver<Result<Outcome, StorageError>>,
}

/// The last public board and the off-tick refresh in flight.
#[derive(Default)]
pub(super) struct BoardState {
    board: Option<RanchBoard>,
    refresh: Option<oneshot::Receiver<Result<RanchBoard, StorageError>>>,
    next_refresh: Option<Instant>,
}

/// The ranch bound to the counter in reach, if it trades mounts now and serves this explorer.
fn resolve(region: &RegionState, session: &SessionState, ground: &GroundState) -> Option<String> {
    let service = region.counter_in_reach(session.lease)?;
    let reputation = region.standing(session.lease.entity()).ok()?.reputation;
    if !service.admits(reputation) || !service.offers("mount_trade") {
        return None;
    }
    let ranch = ground.hunting.catalog.ranches.get(&service.id)?;
    (ranch.region_id == region.definition().key()).then(|| ranch.id.clone())
}

impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground): (Option<&RegionState>, &GroundState),
        (revision, action): (u64, RanchAction),
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        // A modal opened earlier grants nothing: reach is checked again for every request.
        let Some(ranch) = region.and_then(|r| resolve(r, session, ground)) else {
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
            ranch,
            revision,
            action,
        };
        match db.try_ranch(request) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                receiver,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

fn result_code(result: RanchResult) -> ResultCode {
    match result {
        RanchResult::Ready | RanchResult::Applied => ResultCode::Accepted,
        RanchResult::Stale | RanchResult::OfferChanged | RanchResult::Sold => ResultCode::StaleView,
        _ => ResultCode::RuleRejected,
    }
}

impl Owner {
    pub(super) fn finish_ranches(&mut self, now: Instant) {
        let mut fresh = None;
        for resident in self.residents.values_mut() {
            let Some(pending) = resident.ranch.as_mut() else {
                continue;
            };
            let completed = match pending.receiver.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => continue,
                Ok(Ok(outcome)) => Some(outcome),
                _ => None,
            };
            let Some(pending) = resident.ranch.take() else {
                continue;
            };
            let Some(outcome) = completed else {
                // The purchase may have committed: reauthentication reloads the roster and the
                // client asks the same revision again, which replays its receipt.
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            };
            // The bought individual joins the live roster now, unselected, where it stands:
            // nothing teleports, and the Casa da Montaria lists it on the next stable view.
            if let Some(entry) = &outcome.admitted
                && self.world.admit_individual(resident.handle, entry).is_err()
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            }
            let view = outcome.view;
            if view.wallet_revision >= resident.wallet.revision && view.wallet_revision > 0 {
                resident.wallet = Wallet {
                    balance: view.wallet,
                    revision: view.wallet_revision,
                };
            }
            fresh = newer(fresh, outcome.board);
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if pending.input.session != session.lease.binding() {
                continue;
            }
            let code = result_code(view.result);
            if !session.send(ServerMsg::Ranch(view), pending.slot, now)
                || !session.resolve(pending.input, Operation::Resolve(code), code, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
        if let Some(board) = fresh {
            self.adopt_board(board);
        }
        self.refresh_board(now);
        self.push_boards(now);
    }

    fn adopt_board(&mut self, board: RanchBoard) {
        if self
            .ranch
            .board
            .as_ref()
            .is_none_or(|known| known.revision <= board.revision)
        {
            self.ranch.board = Some(board);
        }
    }

    /// Restock off the tick once a period; the board it returns replaces an older one.
    fn refresh_board(&mut self, now: Instant) {
        if let Some(receiver) = self.ranch.refresh.as_mut() {
            match receiver.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => return,
                Ok(Ok(board)) => {
                    self.ranch.refresh = None;
                    self.adopt_board(board);
                }
                Ok(Err(error)) => {
                    tracing::warn!(?error, "the ranch board refresh failed");
                    self.ranch.refresh = None;
                }
                Err(_) => self.ranch.refresh = None,
            }
        }
        if self.ranch.next_refresh.is_some_and(|at| now < at) {
            return;
        }
        let Some(ranch) = self.ground.hunting.catalog.ranches.keys().next().cloned() else {
            return;
        };
        self.ranch.next_refresh = Some(now + REFRESH_PERIOD);
        if let Ok(receiver) = self
            .db
            .try_ranch_refresh(self.ground.hunting.clone(), ranch)
        {
            self.ranch.refresh = Some(receiver);
        }
    }

    /// Every session in the ranch's region holds the current board; a new session, a region
    /// change or a new revision sends it again.
    fn push_boards(&mut self, now: Instant) {
        let Some(board) = self.ranch.board.as_ref() else {
            return;
        };
        let Some(region) = self
            .ground
            .hunting
            .catalog
            .ranches
            .get(&board.ranch)
            .map(|def| def.region_id.as_str())
        else {
            return;
        };
        for resident in self.residents.values_mut() {
            let here = self
                .world
                .region(resident.handle.region)
                .is_some_and(|r| r.definition().key() == region);
            push_board(resident, board, here, now);
        }
    }
}

fn newer(known: Option<RanchBoard>, board: RanchBoard) -> Option<RanchBoard> {
    match known {
        Some(known) if known.revision > board.revision => Some(known),
        _ => Some(board),
    }
}

fn push_board(resident: &mut Resident, board: &RanchBoard, here: bool, now: Instant) {
    let Some(session) = resident.session.as_ref() else {
        resident.ranch_board = None;
        return;
    };
    let binding = session.lease.binding();
    if !here {
        resident.ranch_board = None;
        return;
    }
    if resident.ranch_board == Some((binding, board.revision)) {
        return;
    }
    if let Some(slot) = session.reserve_control()
        && session.send(ServerMsg::RanchBoard(board.clone()), slot, now)
    {
        resident.ranch_board = Some((binding, board.revision));
    }
}
