//! Authoritative frontier portal connectivity, durable IDs and habitat spawns.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::{
    CharacterId, CharacterRevision, Position, RegionId, Tick,
    content::{Catalog, DefinitionKind},
    navigation::NavGrid,
};

#[test]
fn every_portal_has_a_reachable_return_for_the_largest_mount() {
    let catalog = Catalog::shipped().unwrap();
    let footprint = catalog
        .mount()
        .stable_mounts()
        .iter()
        .map(|mount| mount.footprint_half_extent_cm())
        .chain(
            catalog
                .mount()
                .evolution()
                .iter()
                .map(|stage| stage.footprint_half_extent_cm()),
        )
        .fold(catalog.mount().footprint_half_extent_cm(), i32::max);
    let mut edges = 0;
    for (number, name) in (1..).zip([
        "capital",
        "outer-forest",
        "river-basin",
        "ancient-highlands",
        "beginners-city",
        "trail-forest-1",
        "trail-forest-2",
        "trail-forest-3",
        "trail-forest-4",
        "trail-forest-5",
        "scorched-lands",
        "sand-desert",
        "frozen-desert",
        "bandit-city",
        "ancestral-arena",
    ]) {
        let id = RegionId::new(number).unwrap();
        let region = catalog.region_by_id(id).unwrap();
        assert_eq!(catalog.region_id(name), Some(id));
        assert_eq!(region.key(), name);
        let grid = NavGrid::build(region, footprint);
        for passage in region.passages() {
            let trigger = passage.trigger();
            let (a, b) = (trigger.min(), trigger.max());
            let center = Position::new((a.x_cm + b.x_cm) / 2, (a.z_cm + b.z_cm) / 2);
            for arrival in region.arrival_positions() {
                assert!(region.is_walkable(arrival, footprint));
                assert!(!trigger.contains(arrival));
                assert!(
                    grid.route(region, arrival, center).is_some(),
                    "{name} {arrival:?} -> {}",
                    passage.key()
                );
            }
            let target = catalog.region(passage.destination_region()).unwrap();
            assert!(
                target
                    .passages()
                    .iter()
                    .any(|back| back.destination_region() == name)
            );
            let landing = target
                .spawn_pad_position(passage.destination_pad())
                .unwrap();
            assert!(target.is_walkable(landing, footprint));
            assert!(
                target
                    .passages()
                    .iter()
                    .all(|gate| !gate.trigger().contains(landing))
            );
            edges += 1;
        }
    }
    // ADR-0070: the River Basin road to the Ancestral Arena adds one edge each way.
    assert_eq!(edges, 30);
    assert!(catalog.region_by_id(RegionId::new(16).unwrap()).is_none());
}

#[test]
fn both_frontier_habitats_spawn_the_regular_family_and_live_alpha_in_view() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 21, 740);
    for (key, habitat, species, count) in [
        ("river-basin", "irritator-oxbow", "irritator", 4),
        ("ancient-highlands", "megatherium-glade", "megatherium", 3),
    ] {
        let region_id = catalog.region_id(key).unwrap();
        let region = catalog.region_by_id(region_id).unwrap();
        let center = region.spawn_pad_position(habitat).unwrap();
        let position = Position::new(center.x_cm, center.z_cm + 1300);
        let viewer = world
            .spawn_character(
                region_id,
                CharacterId::new(region_id.get()).unwrap(),
                CharacterRevision::FIRST,
                position,
            )
            .unwrap();
        for tick in 1..=12 {
            world.step(region_id, Tick::new(tick)).unwrap();
        }
        let region = world.region(region_id).unwrap();
        let rows = region.project_view(viewer, &[], &[]).unwrap();
        let fauna: Vec<_> = rows
            .iter()
            .filter(|row| row.content.kind == DefinitionKind::Creature)
            // ADR-0035: speeds are individual, so a neighbouring territory's animal can
            // stand in view; the contract is about this habitat's family.
            .filter(|row| row.content.key.starts_with(species))
            .collect();
        assert_eq!(fauna.len(), count, "{key}");
        assert_eq!(
            fauna
                .iter()
                .filter(|row| row.content.key == species)
                .count(),
            count - 1
        );
        assert_eq!(
            fauna
                .iter()
                .filter(|row| row.content.key == format!("{species}-alpha"))
                .count(),
            1
        );
    }
}
