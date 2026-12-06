//! ADR-0056: what each explorer in view wears, as the authority's attire notices named it for
//! this connection's current region epoch.

use std::collections::BTreeMap;

use bevy::prelude::Resource;
use tbg_world_protocol::AttireNotice;

use crate::appearance::Attire;

/// ponytail: a book never holds more than this many attires; past it, those of entities no
/// longer in view are dropped, and such an entity shows bare until the next region begin.
/// Upgrade: a server-acknowledged eviction.
const MAX_ATTIRES: usize = 4096;

/// Each dressed entity's pieces and attire revision, keyed by entity id and generation.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct AttireBook {
    attires: BTreeMap<(u64, u64), (u32, Attire)>,
}

impl AttireBook {
    /// The newest attire of the entity of an `EntityRow`, if the authority sent one.
    pub(crate) fn get(&self, entity_id: u64, entity_generation: u64) -> Option<(u32, Attire)> {
        self.attires.get(&(entity_id, entity_generation)).copied()
    }

    pub(super) fn clear(&mut self) {
        self.attires.clear();
    }

    /// Keep a notice; an older revision never replaces a newer one. Visuals this build does not
    /// know are kept and simply not drawn.
    pub(super) fn record(&mut self, notice: &AttireNotice, tracked: impl Fn(&(u64, u64)) -> bool) {
        let key = (notice.entity_id, notice.entity_generation);
        if self
            .attires
            .get(&key)
            .is_some_and(|(revision, _)| *revision > notice.revision)
        {
            return;
        }
        if !self.attires.contains_key(&key) && self.attires.len() >= MAX_ATTIRES {
            self.attires.retain(|key, _| tracked(key));
        }
        let attire = Attire::from_pieces(notice.pieces.iter().map(|p| (p.slot, p.visual, p.dye)));
        self.attires.insert(key, (notice.revision, attire));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::AttirePiece;

    fn notice(revision: u32, visual: u16) -> AttireNotice {
        AttireNotice {
            entity_id: 5,
            entity_generation: 1,
            revision,
            pieces: vec![AttirePiece {
                slot: 1,
                visual,
                dye: 2,
                pattern: 0,
            }],
        }
    }

    #[test]
    fn adr0056_book_keeps_the_newest_attire_per_entity() {
        let mut book = AttireBook::default();
        book.record(&notice(3, 13), |_| true);
        book.record(&notice(2, 1), |_| true);
        let (revision, attire) = book.get(5, 1).unwrap();
        assert_eq!((revision, attire.0[1].visual, attire.0[1].dye), (3, 13, 2));
        book.record(&notice(4, 0), |_| true);
        assert!(
            !book.get(5, 1).unwrap().1.visible(),
            "a removal clears the slot"
        );
        assert_eq!(book.get(5, 2), None, "another generation is another entity");
        book.clear();
        assert_eq!(book.get(5, 1), None);
    }
}
