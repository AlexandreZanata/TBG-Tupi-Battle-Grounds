//! The Ancestral Arena at the server (`ADR-0070`): requests at the trust boundary, the private
//! arena views pushed to explorers in an arena region, and finished bouts settled into records
//! and Chronicles objectives. The region authority decides every hit, knockout and result.

mod requests;
mod settle;
mod view;

use std::collections::VecDeque;

use tbg_world_core::{ArenaEvent, RegionId};
use tbg_world_protocol::ArenaRecord;
use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::persistence::{StorageError, arena::BoutSettle};

type Received<T> = oneshot::Receiver<Result<T, StorageError>>;

/// Counted bouts remembered per explorer for the distinct-opponent rule.
const RIVAL_MEMORY: usize = 8;
/// Attempts to write one finished bout before it is dropped from the queue (statistics only).
const SETTLE_ATTEMPTS: u8 = 5;

/// One explorer's arena state at the server.
pub(crate) struct ResidentArena {
    record: ArenaRecord,
    load: Load,
    /// The region and arena revision of the last view sent.
    sent: Option<(RegionId, u64)>,
    epoch: u64,
    last_push: Option<Instant>,
    /// Opponent sets of bouts that counted for Chronicles objectives, newest last.
    rivals: VecDeque<Vec<i64>>,
}

enum Load {
    Idle,
    Pending(Received<Option<ArenaRecord>>),
    Done,
}

impl Default for ResidentArena {
    fn default() -> Self {
        Self {
            record: ArenaRecord::default(),
            load: Load::Idle,
            sent: None,
            epoch: 0,
            last_push: None,
            rivals: VecDeque::new(),
        }
    }
}

impl ResidentArena {
    fn next_epoch(&mut self) -> u64 {
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.epoch
    }

    /// Whether a bout against `rivals` may count: never the same opponents as a recent one.
    fn fresh_rivals(&mut self, mut rivals: Vec<i64>) -> bool {
        rivals.sort_unstable();
        if self.rivals.contains(&rivals) {
            return false;
        }
        if self.rivals.len() == RIVAL_MEMORY {
            self.rivals.pop_front();
        }
        self.rivals.push_back(rivals);
        true
    }
}

/// Bouts waiting to be written.
#[derive(Default)]
pub(crate) struct ArenaRuntime {
    inbox: Vec<(RegionId, ArenaEvent)>,
    queue: VecDeque<(BoutSettle, u8)>,
    writing: Option<(BoutSettle, u8, Received<bool>)>,
}

impl ArenaRuntime {
    /// Take the arena events one region step reported.
    pub(super) fn collect(&mut self, region: RegionId, events: Vec<ArenaEvent>) {
        self.inbox
            .extend(events.into_iter().map(|event| (region, event)));
    }

    pub(super) fn settled(&self) -> bool {
        self.inbox.is_empty() && self.queue.is_empty() && self.writing.is_none()
    }
}
