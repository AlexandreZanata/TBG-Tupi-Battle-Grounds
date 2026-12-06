//! Which lives the explorer may strike or shoot, mirroring the authority's fauna rule.

use tbg_world_core::content::{Catalog, DefinitionKind, Temperament};
use tbg_world_protocol::EntityLife;

/// A live row, or a passive herd member walking home: the authority lets a passive herbivore be
/// frightened again on its way back (ADR-0025), so a fleeing capybara stays a target. A returning
/// combatant is off limits until it is home (C013-I04), and so is anything defeated or parked.
pub(in crate::game) fn huntable_life(
    catalog: &Catalog,
    content_ref: u16,
    life: EntityLife,
) -> bool {
    match life {
        EntityLife::Live => true,
        EntityLife::Returning => catalog
            .definition_id(content_ref)
            .filter(|id| id.kind == DefinitionKind::Creature)
            .and_then(|id| catalog.species(id.key))
            .is_some_and(|(_, species)| species.temperament() == Temperament::Passive),
        EntityLife::Defeated | EntityLife::Parked => false,
    }
}
