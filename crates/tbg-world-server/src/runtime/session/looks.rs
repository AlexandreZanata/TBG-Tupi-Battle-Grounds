//! ADR-0047: deliver each custom look in view once per entity and revision, oldest first, on a
//! credit of its own so a crowd of new faces never delays a receipt, transfer or respawn.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use tbg_world_core::EntityHandle;
use tbg_world_protocol::{AppearanceNotice, ServerMsg};
use tokio::sync::Semaphore;
use tokio::time::Instant;

use super::{SessionState, reserve};
use crate::persistence::{VersionedIdentity, accounts::StoredIdentity};

/// GAME-DESIGN (Proposed, ADR-0047): appearance notices one session receives per tick.
pub(super) const MAX_APPEARANCE_NOTICES: usize = 8;
/// ponytail: a connection remembers at most this many delivered looks; past it, the looks of
/// entities outside the view are forgotten and sent again if they return. Upgrade: evict by
/// the age of the last sighting.
const MAX_REMEMBERED_LOOKS: usize = 512;

/// What a projected row shows, the recipe behind a custom look's ordinal, and the public name.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct Look {
    pub(in crate::runtime) wire: u8,
    pub(in crate::runtime) custom: Option<StoredIdentity>,
    /// Wire 1.25: the public name and ID, shown to connections that opted in.
    pub(in crate::runtime) public: Option<Arc<VersionedIdentity>>,
}

/// The looks this connection holds. The client keeps the same book for one region epoch,
/// so every view reset forgets it on both sides.
pub(super) struct LookLedger {
    credit: Arc<Semaphore>,
    /// The revision this connection last received, per entity.
    sent: BTreeMap<EntityHandle, u32>,
    /// Entities seen in view whose look the connection lacks, oldest sighting first.
    waiting: VecDeque<EntityHandle>,
}

impl LookLedger {
    pub(super) fn new() -> Self {
        Self {
            credit: Arc::new(Semaphore::new(MAX_APPEARANCE_NOTICES)),
            sent: BTreeMap::new(),
            waiting: VecDeque::new(),
        }
    }

    /// Forget every delivered look; the notices still queued keep their credit.
    pub(super) fn forget(&mut self) {
        self.sent.clear();
        self.waiting.clear();
    }

    /// The custom look `handle` shows that this connection has not received at its revision.
    fn missing(
        &self,
        handle: EntityHandle,
        looks: &BTreeMap<EntityHandle, Look>,
    ) -> Option<StoredIdentity> {
        let custom = looks.get(&handle)?.custom?;
        (self.sent.get(&handle) != Some(&custom.revision)).then_some(custom)
    }
}

impl SessionState {
    /// After a published view: queue the custom looks it shows that this connection lacks,
    /// then send up to the per-tick cap, oldest first. A look left over waits for the next view.
    pub(in crate::runtime) fn publish_looks(
        &mut self,
        looks: &BTreeMap<EntityHandle, Look>,
        now: Instant,
    ) {
        // Only the published view is owed a look; a later sighting queues an entity again.
        let view = &self.previous;
        self.looks.waiting.retain(|handle| view.contains(handle));
        for &handle in &self.previous {
            if self.looks.missing(handle, looks).is_some() && !self.looks.waiting.contains(&handle)
            {
                self.looks.waiting.push_back(handle);
            }
        }
        let mut sent = 0;
        while sent < MAX_APPEARANCE_NOTICES
            && let Some(&handle) = self.looks.waiting.front()
        {
            let Some(custom) = self.looks.missing(handle, looks) else {
                self.looks.waiting.pop_front();
                continue;
            };
            let Ok(slot) = reserve(&self.looks.credit) else {
                break;
            };
            let notice = ServerMsg::Appearance(AppearanceNotice {
                entity_id: handle.id.get(),
                entity_generation: handle.generation.get(),
                revision: custom.revision,
                recipe: custom.recipe.encode(),
            });
            if !self.send(notice, slot, now) {
                break;
            }
            self.looks.sent.insert(handle, custom.revision);
            self.looks.waiting.pop_front();
            sent += 1;
        }
        if self.looks.sent.len() > MAX_REMEMBERED_LOOKS {
            let view = &self.previous;
            self.looks.sent.retain(|handle, _| view.contains(handle));
        }
    }
}
