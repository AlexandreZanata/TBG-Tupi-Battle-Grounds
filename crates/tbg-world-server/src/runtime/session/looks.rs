//! ADR-0047: deliver each custom look in view once per entity and revision, oldest first, on a
//! credit of its own so a crowd of new faces never delays a receipt, transfer or respawn.

use std::collections::BTreeMap;
use std::sync::Arc;

use tbg_world_core::EntityHandle;
use tbg_world_protocol::{AppearanceNotice, ServerMsg};
use tokio::time::Instant;

use super::SessionState;
use crate::persistence::{VersionedIdentity, accounts::StoredIdentity};

/// GAME-DESIGN (Proposed, ADR-0047): appearance notices one session receives per tick.
pub(super) const MAX_APPEARANCE_NOTICES: usize = 8;

/// What a projected row shows, the recipe behind a custom look's ordinal, and the public name.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct Look {
    pub(in crate::runtime) wire: u8,
    pub(in crate::runtime) custom: Option<StoredIdentity>,
    /// Wire 1.25: the public name and ID, shown to connections that opted in.
    pub(in crate::runtime) public: Option<Arc<VersionedIdentity>>,
}

impl SessionState {
    /// After a published view: queue the custom looks it shows that this connection lacks,
    /// then send up to the per-tick cap, oldest first. A look left over waits for the next view.
    /// The client keeps the same book for one region epoch, so every view reset forgets it.
    pub(in crate::runtime) fn publish_looks(
        &mut self,
        looks: &BTreeMap<EntityHandle, Look>,
        now: Instant,
    ) {
        let custom = |handle: EntityHandle| looks.get(&handle)?.custom;
        let revision = |handle| custom(handle).map(|c| c.revision);
        self.looks.queue(&self.previous, revision);
        let mut sent = 0;
        while sent < MAX_APPEARANCE_NOTICES
            && let Some((handle, revision, slot)) = self.looks.next(revision)
            && let Some(custom) = custom(handle)
        {
            let notice = ServerMsg::Appearance(AppearanceNotice {
                entity_id: handle.id.get(),
                entity_generation: handle.generation.get(),
                revision,
                recipe: custom.recipe.encode(),
            });
            if !self.send(notice, slot, now) {
                break;
            }
            self.looks.delivered(handle, revision);
            sent += 1;
        }
        self.looks.trim(&self.previous);
    }
}
