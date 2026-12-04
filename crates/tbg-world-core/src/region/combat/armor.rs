//! The single armor lookup for any struck body (ADR-0035).

use crate::entity::{Entity, EntityKind};
use crate::region::RegionState;

impl RegionState {
    /// Wild individuals use their own armor; a rider uses the ridden dinosaur's.
    pub(in crate::region) fn defense_of(&self, target: &Entity) -> u16 {
        match &target.kind {
            EntityKind::Fauna(_) => self.species_of(target.handle).map_or(0, |s| s.defense),
            EntityKind::Character(character) => character.defense,
            _ => 0,
        }
    }

    /// A mounted strike uses the ridden individual's natural attack.
    pub(in crate::region) fn natural_damage(&self, actor: &Entity) -> u16 {
        actor
            .character()
            .ok()
            .and_then(|character| character.natural_damage)
            .unwrap_or(self.attack.damage_hp)
    }
}
