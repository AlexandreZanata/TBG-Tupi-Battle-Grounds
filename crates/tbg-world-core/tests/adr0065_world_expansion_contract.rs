//! ADR-0065 World Expansion contract tests (`C005`, `C014`, `C015`, `C021`):
//! - Square Explorer City >2x old area, 100% safe, plantations, small mobs, 6 icon-only signposts, no young capybaras.
//! - Beginners' City has zero portals, direct road link to Explorer City, and houses the young capybara pen.
//! - Five trail forests form a connected trail with strictly rising level bands ending in Scorched Badlands.
//! - The island can be travelled by road, with just two portal pairs in Explorer City (ADR-0076).
//! - Every `PassageKind::Portal` across all regions is dressed in `assets/presentation/gateways.json`.

use std::collections::{BTreeSet, VecDeque};
use tbg_world_core::{
    Position, RiskTier,
    content::{BANDIT_NPCS_REVISION, Catalog, PassageKind, RegionBiome},
    navigation::NavGrid,
};

#[test]
fn adr0065_c005_square_explorer_city_and_beginners_city_contract() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    // Later revisions (ADR-0067 and on) keep this content; only the floor is pinned here.
    assert!(catalog.revision() >= BANDIT_NPCS_REVISION);
    // ADR-0070 adds the Ancestral Arena as region 15.
    assert_eq!(catalog.regions().len(), 15);

    // 1. Explorer City: exact square, >2x old 12,877 m^2 area, 100% Green Safe Zone.
    let city = catalog.region("capital").expect("capital");
    let b = city.bounds();
    let w_cm = i64::from(b.max().x_cm) - i64::from(b.min().x_cm);
    let h_cm = i64::from(b.max().z_cm) - i64::from(b.min().z_cm);
    assert_eq!(w_cm, h_cm, "Explorer City must be square");
    let area_m2 = (w_cm / 100) * (h_cm / 100);
    assert!(
        area_m2 > 12_877 * 2,
        "Explorer City area ({area_m2} m^2) must be >2x previous 12,877 m^2"
    );
    assert_eq!(city.default_risk(), RiskTier::Green);
    assert!(city.red_zones().is_empty());

    // Young capybara pen moved OUT of Explorer City; small peaceful city mobs inhabit it instead.
    assert!(
        city.species()
            .iter()
            .all(|s| s.key() != "capybara-juvenile"),
        "capybara-juvenile must move out of Explorer City"
    );
    assert!(
        city.species().len() >= 3,
        "Explorer City must have small mobs"
    );

    // All 6 icon-only district signposts present in Explorer City.
    let sign_assets: BTreeSet<&str> = city
        .structures()
        .iter()
        .map(|s| s.asset_id())
        .filter(|id| id.starts_with("city_sign_"))
        .collect();
    for expected in [
        "city_sign_market_a",
        "city_sign_ranch_a",
        "city_sign_forge_a",
        "city_sign_farm_a",
        "city_sign_plaza_a",
        "city_sign_beginners_a",
    ] {
        assert!(
            sign_assets.contains(expected),
            "Explorer City missing icon-only district signpost {expected}"
        );
    }

    // Plantations present in Explorer City.
    let farms = city
        .structures()
        .iter()
        .filter(|s| s.asset_id() == "city_resource_farm_a")
        .count();
    assert!(farms >= 4, "Explorer City must have plantations");

    // 2. Beginners' City: 100% safe, ZERO portals, direct Road link to capital, houses capybara-juvenile.
    let beginners = catalog.region("beginners-city").expect("beginners-city");
    assert_eq!(beginners.default_risk(), RiskTier::Green);
    assert!(beginners.red_zones().is_empty());
    assert!(
        beginners
            .passages()
            .iter()
            .all(|p| p.kind() == PassageKind::Road),
        "Beginners' City must have ZERO portals"
    );
    assert!(
        beginners
            .passages()
            .iter()
            .any(|p| p.kind() == PassageKind::Road && p.destination_region() == "capital"),
        "Beginners' City must connect directly to Explorer City by road"
    );
    assert!(
        city.passages()
            .iter()
            .any(|p| p.kind() == PassageKind::Road && p.destination_region() == "beginners-city"),
        "Explorer City must connect directly to Beginners' City by road"
    );
    assert!(
        beginners
            .species()
            .iter()
            .any(|s| s.key() == "capybara-juvenile"),
        "Beginners' City must house the moved young capybara pen"
    );

    // Verify mounted navigation reaches both the direct road exit and every portal in Explorer City.
    let nav = NavGrid::build(city, 150);
    let plaza = city.default_spawn_position();
    for passage in city.passages() {
        let tr = passage.trigger();
        let target = Position::new(
            (tr.min().x_cm + tr.max().x_cm) / 2,
            (tr.min().z_cm + tr.max().z_cm) / 2,
        );
        assert!(
            nav.route(city, plaza, target).is_some(),
            "Explorer City plaza must have mounted route to {}",
            passage.key()
        );
    }
}

#[test]
fn adr0065_c014_five_trail_forests_scorched_and_connected_deserts() {
    let catalog = Catalog::shipped().expect("shipped rev 28 catalog");

    // 5 trail forests chained from outer-forest -> trail-forest-1..5 -> scorched-lands
    let chain = [
        "outer-forest",
        "trail-forest-1",
        "trail-forest-2",
        "trail-forest-3",
        "trail-forest-4",
        "trail-forest-5",
        "scorched-lands",
    ];
    for pair in chain.windows(2) {
        let a = catalog.region(pair[0]).expect(pair[0]);
        let b = catalog.region(pair[1]).expect(pair[1]);
        assert!(
            a.passages()
                .iter()
                .any(|p| p.destination_region() == pair[1]),
            "{} must lead to {}",
            pair[0],
            pair[1]
        );
        assert!(
            b.passages()
                .iter()
                .any(|p| p.destination_region() == pair[0]),
            "{} must lead back to {}",
            pair[1],
            pair[0]
        );
    }

    // Monotonically rising wild creature levels across the 5 trail forests!
    let mut prev_min = 0u16;
    for i in 1..=5 {
        let key = format!("trail-forest-{i}");
        let reg = catalog.region(&key).unwrap();
        let min_lvl = reg
            .territories()
            .iter()
            .flat_map(|t| {
                t.residents().iter().filter_map(|r| {
                    catalog
                        .genetics()
                        .unwrap()
                        .levels(t.key(), r.species_key())
                        .and_then(|d| d.bounds())
                        .map(|(lo, _)| lo)
                })
            })
            .min()
            .expect("trail forest levels");
        assert!(
            min_lvl > prev_min,
            "{key} min level ({min_lvl}) must rise above previous ({prev_min})"
        );
        prev_min = min_lvl;
    }

    // Biome tags on the 3 harsh frontier zones
    assert_eq!(
        catalog.region("scorched-lands").unwrap().biome(),
        RegionBiome::Scorched
    );
    assert_eq!(
        catalog.region("sand-desert").unwrap().biome(),
        RegionBiome::SandDesert
    );
    assert_eq!(
        catalog.region("frozen-desert").unwrap().biome(),
        RegionBiome::FrozenDesert
    );

    // C005-I06. Every gate can be approached on foot, the road graph joins the island,
    // and the arena is the sole destination separate from that graph.
    let mut roads = BTreeSet::from(["capital"]);
    let mut queue = VecDeque::from(["capital"]);
    let mut portal_pairs = BTreeSet::new();
    while let Some(source) = queue.pop_front() {
        let region = catalog.region(source).unwrap();
        let walker = catalog.mount().rider().footprint_half_extent_cm();
        let nav = NavGrid::build(region, walker);
        for passage in region.passages() {
            let destination = catalog.region(passage.destination_region()).unwrap();
            let trigger = passage.trigger();
            let point = Position::new(
                trigger.min().x_cm.midpoint(trigger.max().x_cm),
                trigger.min().z_cm.midpoint(trigger.max().z_cm),
            );
            assert!(
                nav.route(region, region.default_spawn_position(), point)
                    .is_some(),
                "{source}/{} requires an accessible on-foot approach",
                passage.key()
            );
            let return_gate = destination
                .passages()
                .iter()
                .find(|gate| gate.kind() == passage.kind() && gate.destination_region() == source)
                .expect("every crossing has a return");
            if passage.is_portal() {
                let mut pair = [source, destination.key()];
                pair.sort_unstable();
                portal_pairs.insert(pair);
                continue;
            }
            let to = return_gate.trigger();
            let global = |r: &tbg_world_core::content::RegionDefinition, p: Position| {
                let origin = r.world_origin();
                Position::new(origin.x_cm + p.x_cm, origin.z_cm + p.z_cm)
            };
            let back = global(
                destination,
                Position::new(
                    to.min().x_cm.midpoint(to.max().x_cm),
                    to.min().z_cm.midpoint(to.max().z_cm),
                ),
            );
            let point = global(region, point);
            assert!(
                (point.x_cm == back.x_cm && point.z_cm.abs_diff(back.z_cm) <= 1_200)
                    || (point.z_cm == back.z_cm && point.x_cm.abs_diff(back.x_cm) <= 1_200),
                "{source} and {} must meet on the same trail",
                destination.key(),
            );
            if roads.insert(destination.key()) {
                queue.push_back(destination.key());
            }
        }
    }
    assert_eq!(roads.len(), catalog.regions().len() - 1);
    assert!(roads.contains("sand-desert") && roads.contains("frozen-desert"));
    assert!(!roads.contains("ancestral-arena"));
    assert_eq!(
        portal_pairs,
        BTreeSet::from([["ancestral-arena", "capital"], ["capital", "frozen-desert"]]),
    );
    let capital = catalog.region("capital").unwrap();
    let city_portals: Vec<_> = capital
        .passages()
        .iter()
        .filter(|p| p.is_portal())
        .collect();
    assert_eq!(city_portals.len(), 2);
    assert!(city_portals.iter().any(|p| p.trigger().max().x_cm < 0));
    assert!(city_portals.iter().any(|p| p.trigger().min().x_cm > 0));
    let portal_endpoints = catalog
        .regions()
        .iter()
        .flat_map(|r| r.passages())
        .filter(|p| p.is_portal())
        .count();
    assert_eq!(portal_endpoints, 4);

    // Every portal end has one authored portal look. Road gates use static biome dressing.
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/presentation/gateways.json"
    ))
    .expect("gateways.json");
    let entries: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
    let dressed: BTreeSet<(String, String)> = entries["placements"]
        .as_array()
        .expect("placements array")
        .iter()
        .map(|e| {
            (
                e["region"].as_str().unwrap().to_owned(),
                e["passage"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    for region in catalog.regions() {
        for passage in region.passages() {
            let key = (region.key().to_owned(), passage.key().to_owned());
            match passage.kind() {
                PassageKind::Portal => assert!(
                    dressed.contains(&key),
                    "portal {}:{} missing gateway in assets/presentation/gateways.json",
                    key.0,
                    key.1
                ),
                PassageKind::Road => assert!(
                    !dressed.contains(&key),
                    "road crossing {}:{} must NOT have a portal gateway",
                    key.0,
                    key.1
                ),
            }
        }
    }
}
