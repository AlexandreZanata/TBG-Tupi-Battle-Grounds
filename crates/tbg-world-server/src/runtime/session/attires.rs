//! ADR-0048: deliver what each explorer in view wears once per entity and attire revision,
//! oldest first, on a credit of its own. Attire never rides in a snapshot: a notice names the
//! slot, public visual and dye of each worn piece, never a mesh, texture or model.

use tbg_world_core::RegionState;
use tbg_world_protocol::{AttireNotice, AttirePiece, ServerMsg};
use tokio::time::Instant;

use super::SessionState;

/// GAME-DESIGN (Proposed, ADR-0048): attire notices one session receives per tick.
pub(super) const MAX_ATTIRE_NOTICES: usize = 8;

impl SessionState {
    /// After a published view: queue the explorers it shows whose attire this connection
    /// lacks, then send up to the per-tick cap. Revision 0 (nothing ever worn) is never sent:
    /// the client draws the bare body. Pieces without a visual (rings, amulets) stay private.
    pub(in crate::runtime) fn publish_attires(&mut self, region: &RegionState, now: Instant) {
        let revision = |handle| region.attire(handle).map(|(r, _)| r).filter(|r| *r > 0);
        self.attires.queue(&self.previous, revision);
        let mut sent = 0;
        while sent < MAX_ATTIRE_NOTICES
            && let Some((handle, revision, slot)) = self.attires.next(revision)
            && let Some((_, worn)) = region.attire(handle)
        {
            let notice = ServerMsg::Attire(AttireNotice {
                entity_id: handle.id.get(),
                entity_generation: handle.generation.get(),
                revision,
                pieces: worn
                    .iter()
                    .filter(|p| p.visual > 0)
                    .map(|p| AttirePiece {
                        slot: p.slot,
                        visual: p.visual,
                        dye: p.dye,
                        pattern: 0,
                    })
                    .collect(),
            });
            if !self.send(notice, slot, now) {
                break;
            }
            self.attires.delivered(handle, revision);
            sent += 1;
        }
        self.attires.trim(&self.previous);
    }
}
