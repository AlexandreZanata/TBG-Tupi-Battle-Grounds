//! ECO07 productive establishments (ADR-0050): every wild counter is reachable on foot and
//! mounted from its region's arrival, protected, and kept clear of creature habitats,
//! arrival pads and passages.

use tbg_world_core::{
    Position,
    content::{Bounds, Catalog, RegionDefinition},
    navigation::NavGrid,
};

const SITES: [(&str, &str); 3] = [
    ("outer-forest", "forest_sawmill"),
    ("river-basin", "basalt_quarry"),
    ("ancient-highlands", "highland_mine"),
];

/// Kept between an establishment and any creature habitat, beyond the habitat itself.
const HABITAT_MARGIN_CM: i32 = 600;

fn overlaps(a: Bounds, b: (Position, Position)) -> bool {
    a.min().x_cm <= b.1.x_cm
        && b.0.x_cm <= a.max().x_cm
        && a.min().z_cm <= b.1.z_cm
        && b.0.z_cm <= a.max().z_cm
}

fn square(center: Position, half: i32) -> (Position, Position) {
    (
        Position::new(center.x_cm - half, center.z_cm - half),
        Position::new(center.x_cm + half, center.z_cm + half),
    )
}

fn corners(b: Bounds) -> (Position, Position) {
    (b.min(), b.max())
}

/// Every area a creature roams, with the margin, and every arrival or passage trigger.
fn keep_out(catalog: &Catalog, region: &RegionDefinition) -> Vec<(Position, Position)> {
    let mut areas: Vec<_> = region
        .territories()
        .iter()
        .filter_map(|t| {
            let home = region.spawn_pad_position(t.home_pad_key())?;
            Some(square(home, t.habitat_half_extent_cm() + HABITAT_MARGIN_CM))
        })
        .collect();
    let creature = catalog.creature();
    if creature.region_key() == region.key()
        && let Some(home) = region.spawn_pad_position(creature.home_pad_key())
    {
        areas.push(square(home, 1_500));
    }
    areas.extend(region.passages().iter().map(|p| corners(p.trigger())));
    areas.push(square(region.default_spawn_position(), 300));
    areas
}

#[test]
fn eco07_wild_counters_are_reachable_protected_and_clear_of_creatures() {
    let catalog = Catalog::shipped().unwrap();
    for (key, id) in SITES {
        let region = catalog.region(key).unwrap();
        let service = region
            .settlement_services()
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("{key} has {id}"));
        let counter = region.settlement_place(service).unwrap().position();
        assert_eq!(
            region.settlement_at(counter).map(|s| s.id.as_str()),
            Some(id)
        );
        assert!(region.is_safe_zone(counter) && region.is_walkable(counter, 150));
        let grid = NavGrid::build(region, 150);
        let route = grid.route(region, region.default_spawn_position(), counter);
        assert_eq!(route.and_then(|r| r.last().copied()), Some(counter), "{id}");

        let building = region
            .structures()
            .iter()
            .find(|s| s.key() == service.structure_id)
            .and_then(|s| s.footprint())
            .unwrap();
        let zone = region
            .safe_zones()
            .iter()
            .copied()
            .find(|z| z.contains(counter))
            .unwrap();
        for area in keep_out(&catalog, region) {
            assert!(!overlaps(building, area), "{id} building");
            assert!(!overlaps(zone, area), "{id} sanctuary");
        }
    }
}
