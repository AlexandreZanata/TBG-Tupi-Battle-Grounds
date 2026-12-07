//! C012-I06: every defeat returns the explorer to Explorer City, not only a PvP defeat.

use crate::content::Catalog;
use crate::{
    CharacterId, CharacterRevision, EntityHandle, Position, RegionActivation, RegionId,
    RegionRunId, Tick, WorldId, WorldState,
};

const CAPITAL: RegionId = RegionId::FIRST;

fn world(catalog: &Catalog) -> WorldState {
    let activations: Vec<_> = catalog
        .ordered_regions()
        .iter()
        .map(|definition| {
            let region = catalog.region_id(definition.key()).unwrap();
            RegionActivation {
                region,
                catalog_key: definition.key(),
                run: RegionRunId::new(u128::from(region.get())).unwrap(),
            }
        })
        .collect();
    WorldState::with_regions(WorldId::FIRST, catalog, &activations, 0x5442_4734).unwrap()
}

/// One explorer standing in `region`, already defeated by a creature with the respawn due.
fn defeated_in(world: &mut WorldState, region: RegionId, at: Position) -> EntityHandle {
    let handle = world
        .spawn_character(region, CharacterId::FIRST, CharacterRevision::FIRST, at)
        .unwrap();
    let entity = world
        .owning_region(handle)
        .unwrap()
        .entity_mut(handle)
        .unwrap();
    entity.vitals.hp = 0;
    entity.vitals.respawn_at = Some(Tick::ZERO);
    handle
}

fn forest(catalog: &Catalog) -> RegionId {
    let forest = catalog.region_id("outer-forest").unwrap();
    assert_ne!(forest, CAPITAL);
    forest
}

#[test]
fn c012_i06_a_creature_defeat_far_from_the_city_returns_to_explorer_city() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = world(&catalog);
    let forest = forest(&catalog);
    let spawn = world
        .region(forest)
        .unwrap()
        .definition()
        .default_spawn_position();
    let handle = defeated_in(&mut world, forest, spawn);
    assert!(
        !world.region(forest).unwrap().is_pvp_defeat(handle),
        "this defeat is PvE"
    );

    let (revision, home) = world.respawn_destination(handle).unwrap();
    assert_eq!(home.region, CAPITAL, "Explorer City, not the forest pad");
    let capital = world.region(CAPITAL).unwrap().definition();
    assert_eq!(home.position, capital.default_spawn_position());
    assert!(capital.is_safe_zone(home.position));

    let slot = world
        .reserve_character(CAPITAL, CharacterId::FIRST)
        .unwrap();
    let (reborn, lease) = world
        .move_reserved_character(
            handle,
            slot,
            revision.checked_next().unwrap(),
            home.position,
        )
        .unwrap();
    assert!(lease.is_none());
    let city = world.region(CAPITAL).unwrap();
    assert_eq!(city.lives(reborn), 1, "a new life");
    assert_eq!(
        city.player_combat_flags(reborn) & 2,
        0,
        "only a PvP defeat is shielded on arrival"
    );
    assert!(world.region(forest).unwrap().entity_view(handle).is_err());
}

#[test]
fn c012_i06_a_defeat_inside_explorer_city_respawns_on_its_own_pad() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = world(&catalog);
    let pad = world
        .region(CAPITAL)
        .unwrap()
        .definition()
        .default_spawn_position();
    let handle = defeated_in(&mut world, CAPITAL, pad);
    let (_, home) = world.respawn_destination(handle).unwrap();
    assert_eq!((home.region, home.position), (CAPITAL, pad));
}

#[test]
fn c012_i06_a_living_explorer_has_no_respawn_destination() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = world(&catalog);
    let forest = forest(&catalog);
    let spawn = world
        .region(forest)
        .unwrap()
        .definition()
        .default_spawn_position();
    let handle = world
        .spawn_character(forest, CharacterId::FIRST, CharacterRevision::FIRST, spawn)
        .unwrap();
    assert!(world.respawn_destination(handle).is_none());
}
