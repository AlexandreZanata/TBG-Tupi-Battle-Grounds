//! A connection's book of per-entity notices sent outside snapshots (ADR-0047 looks, ADR-0056
//! attire): what revision it holds for each entity in view, who still waits, oldest sighting
//! first, and a credit of its own so a crowd never delays a receipt, transfer or respawn.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use tbg_world_core::EntityHandle;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::reserve;

/// ponytail: a connection remembers at most this many delivered revisions per book; past it,
/// those of entities outside the view are forgotten and sent again if they return. Upgrade:
/// evict by the age of the last sighting.
const MAX_REMEMBERED: usize = 512;

pub(super) struct NoticeLedger {
    credit: Arc<Semaphore>,
    /// The revision this connection last received, per entity.
    sent: BTreeMap<EntityHandle, u32>,
    /// Entities seen in view whose notice the connection lacks, oldest sighting first.
    waiting: VecDeque<EntityHandle>,
}

impl NoticeLedger {
    pub(super) fn new(credit: usize) -> Self {
        Self {
            credit: Arc::new(Semaphore::new(credit)),
            sent: BTreeMap::new(),
            waiting: VecDeque::new(),
        }
    }

    /// Forget every delivered notice; the notices still queued keep their credit.
    pub(super) fn forget(&mut self) {
        self.sent.clear();
        self.waiting.clear();
    }

    fn owed(&self, handle: EntityHandle, revision: Option<u32>) -> Option<u32> {
        let revision = revision?;
        (self.sent.get(&handle) != Some(&revision)).then_some(revision)
    }

    /// Queue every entity of the published view whose current revision this connection lacks;
    /// only that view is owed a notice, a later sighting queues an entity again.
    pub(super) fn queue(
        &mut self,
        view: &[EntityHandle],
        revision: impl Fn(EntityHandle) -> Option<u32>,
    ) {
        self.waiting
            .retain(|handle| view.binary_search(handle).is_ok());
        for &handle in view {
            if self.owed(handle, revision(handle)).is_some() && !self.waiting.contains(&handle) {
                self.waiting.push_back(handle);
            }
        }
    }

    /// The oldest entity still owed a notice, its revision and the credit to send it.
    pub(super) fn next(
        &mut self,
        revision: impl Fn(EntityHandle) -> Option<u32>,
    ) -> Option<(EntityHandle, u32, OwnedSemaphorePermit)> {
        while let Some(&handle) = self.waiting.front() {
            let Some(owed) = self.owed(handle, revision(handle)) else {
                self.waiting.pop_front();
                continue;
            };
            let slot = reserve(&self.credit).ok()?;
            return Some((handle, owed, slot));
        }
        None
    }

    /// The front entity's notice left at `revision`.
    pub(super) fn delivered(&mut self, handle: EntityHandle, revision: u32) {
        self.sent.insert(handle, revision);
        self.waiting.pop_front();
    }

    pub(super) fn trim(&mut self, view: &[EntityHandle]) {
        if self.sent.len() > MAX_REMEMBERED {
            self.sent
                .retain(|handle, _| view.binary_search(handle).is_ok());
        }
    }
}
