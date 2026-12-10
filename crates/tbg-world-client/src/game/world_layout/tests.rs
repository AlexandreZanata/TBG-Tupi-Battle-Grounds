//! Unit tests for deterministic world dressing placement invariants.

use super::*;

/// LB-08 (ADR-0068) and ADR-0024.
#[test]
fn solid_props_never_stand_where_characters_walk() {
    let catalog = crate::game::catalog::load().unwrap();
    for region in catalog.regions() {
        let layout = build(region, &catalog);
        assert!(layout.placements.len() > 300, "{} is dressed", region.key());
        for placement in &layout.placements {
            if !placement.presentation.shadows {
                continue;
            }
            let at = Vec2::new(
                placement.transform.translation.x,
                placement.transform.translation.z,
            );
            let blocked = layout
                .solids
                .iter()
                .chain(&layout.water)
                .any(|area| geometry::inset(*area, -0.01).contains(at));
            let outside = rect_distance(layout.bounds, at) > 0.0;
            assert!(
                blocked || outside,
                "{} solid prop at {at} is walkable",
                region.key()
            );
        }
    }
}

/// ADR-0068 LB-07: only walk-through roads cut a trail past the edge.
#[test]
fn the_landscape_continues_roads_through_the_edge_and_closes_around_portals() {
    use tbg_world_core::content::PassageKind;

    let catalog = crate::game::catalog::load().unwrap();
    let capital = catalog.region("capital").unwrap();
    let layout = build(capital, &catalog);
    for road in capital
        .passages()
        .iter()
        .filter(|passage| passage.kind() == PassageKind::Road)
    {
        let (edge, inward) = road_edge(layout.bounds, rect(road.trigger()).center());
        let tread = edge - inward * 8.;
        assert!(layout.path_distance(tread) < 0.01);
        assert!(layout.relief.valley(tread) > 0.9);
    }

    let arena = catalog.region("ancestral-arena").unwrap();
    let layout = build(arena, &catalog);
    let portal = arena.passages().first().unwrap();
    let (edge, inward) = road_edge(layout.bounds, rect(portal.trigger()).center());
    assert!(geometry::gates(arena, layout.bounds).is_empty());
    assert!(layout.relief.valley(edge - inward * 10.) < 0.01);
}

#[test]
fn wet_margin_follows_the_rendered_pond_on_oblique_shores() {
    let area = Rect::from_corners(Vec2::new(6.0, -38.0), Vec2::new(19.0, -34.2));
    let center = area.center();
    for sample in 0..40 {
        let angle = std::f32::consts::TAU * sample as f32 / 40.0;
        let rim = pond_rim_offset(
            center,
            area.width() * 0.5 - 0.16,
            area.height() * 0.5 - 0.16,
            angle,
        );
        assert!(pond_signed_distance(area, center + rim).abs() < 0.001);
        assert!(pond_signed_distance(area, center + rim * 0.8) < 0.0);
    }
}

#[test]
fn turf_cover_keeps_off_the_trodden_tread_and_lines_route_rims() {
    let catalog = crate::game::catalog::load().unwrap();
    for region in catalog.regions() {
        let layout = build(region, &catalog);
        let mut rim = 0;
        for placement in &layout.placements {
            if !matches!(placement.id.as_str(), "forest_grass_a" | "forest_flower_a") {
                continue;
            }
            let at = placement.transform.translation.xz();
            // Shore grass belongs to the pond rim, not to the turf.
            if layout.water.iter().any(|water| water.contains(at)) {
                continue;
            }
            let distance = layout.path_distance(at);
            assert!(distance >= 0.84, "{} tuft on a tread at {at}", region.key());
            rim += usize::from(distance < 1.8);
        }
        if region.biome() == tbg_world_core::content::RegionBiome::Frontier {
            assert!(
                layout.paths.is_empty() || rim > 0,
                "{} has bare route rims",
                region.key()
            );
        } else {
            assert_eq!(
                rim,
                0,
                "{} non-frontier biome should not spawn lush turf tufts along route rims",
                region.key()
            );
        }
    }
}

#[test]
fn micro_habitats_dress_forest_regions_without_touching_walkable_space() {
    // ENV10: walk-through cover keeps off paths and pads; plants that cast shadows stand on
    // obstacles or outside the bounds (checked for every prop by the test above).
    let catalog = crate::game::catalog::load().unwrap();
    for region in catalog.regions() {
        let layout = build(region, &catalog);
        if matches!(
            region.key(),
            "outer-forest" | "river-basin" | "ancient-highlands"
        ) {
            assert!(
                layout.micro.len() >= 3,
                "{} has micro-habitats",
                region.key()
            );
        }
        for placement in &layout.placements {
            if !placement.id.as_str().starts_with("flora_") || placement.presentation.shadows {
                continue;
            }
            let at = placement.transform.translation.xz();
            if rect_distance(layout.bounds, at) > 0.0 {
                continue;
            }
            assert!(
                layout.path_distance(at) > geometry::PATH_HALF_WIDTH_M,
                "{} cover on a path at {at}",
                region.key()
            );
            assert!(
                !layout.pads.iter().any(|pad| pad.contains(at)),
                "{} cover on a pad at {at}",
                region.key()
            );
        }
    }
}

/// LB-05 and LB-08 (ADR-0068), ADR-0070: an arena's coliseum is one level floor, its field and
/// walkway are packed sand, and nothing natural grows anywhere inside its outer wall.
#[test]
fn the_arena_coliseum_is_level_sand_without_plants() {
    let catalog = crate::game::catalog::load().unwrap();
    let region = catalog
        .regions()
        .iter()
        .find(|region| region.arena().is_some())
        .expect("the catalog has an arena region");
    let layout = build(region, &catalog);
    let arena = layout.arena.as_ref().expect("the arena floor is read");
    let center = meters(region.arena().unwrap().field().center());
    assert!(arena.on_sand(center) && arena.on_sand(center + Vec2::new(46.0, 0.0)));
    assert!(!arena.on_sand(center + Vec2::new(52.0, 0.0)));
    for placement in &layout.placements {
        let at = placement.transform.translation;
        if arena.within(Vec2::new(at.x, at.z), 0.0) {
            let id = placement.id.as_str();
            assert!(
                !id.starts_with("flora_") && !id.starts_with("forest_"),
                "{id} grows inside the coliseum at {at}"
            );
        }
    }
    assert!(
        layout
            .micro
            .iter()
            .all(|micro| !arena.within(micro.center, micro.radius))
    );
    for x in (-57..=57).step_by(3) {
        for z in (-45..=53).step_by(3) {
            let at = Vec2::new(x as f32, z as f32);
            if arena.within(at, 0.0) {
                assert!(layout.height(at).abs() < 1e-4, "coliseum floor at {at}");
            }
        }
    }
}

/// ADR-0068 §7 (Seamless Botany): the biome species dress their biomes by substitution, and
/// the large rocks stand only beyond the walkable bounds or on a natural outcrop (LB-08).
#[test]
fn seamless_botany_species_dress_their_biomes() {
    let catalog = crate::game::catalog::load().unwrap();
    let biomes: &[(&str, &[&str])] = &[
        (
            "sand-desert",
            &[
                "flora_cycadeoidea_a",
                "flora_cycadeoidea_b",
                "flora_sabalites_a",
                "rock_desert_mesa_a",
                "rock_desert_hoodoo_a",
            ],
        ),
        (
            "frozen-desert",
            &["flora_deadfall_b", "rock_frozen_snowcap_a"],
        ),
        (
            "scorched-lands",
            &[
                "flora_deadfall_c",
                "rock_scorched_basalt_a",
                "rock_scorched_cinder_a",
            ],
        ),
        (
            "bandit-city",
            &[
                "flora_deadfall_c",
                "flora_sabalites_a",
                "rock_desert_mesa_a",
                "rock_desert_hoodoo_a",
                "rock_scorched_basalt_a",
                "rock_scorched_cinder_a",
            ],
        ),
        (
            "outer-forest",
            &["flora_pityophyllum_c", "flora_deadfall_a"],
        ),
    ];
    let large = [
        "rock_desert_mesa_a",
        "rock_desert_hoodoo_a",
        "rock_scorched_basalt_a",
        "rock_frozen_snowcap_a",
    ];
    for region in catalog.regions() {
        let layout = build(region, &catalog);
        if let Some((_, species)) = biomes.iter().find(|(key, _)| *key == region.key()) {
            for id in *species {
                assert!(
                    layout.placements.iter().any(|p| p.id.as_str() == *id),
                    "{} has {id}",
                    region.key()
                );
            }
        }
        for placement in &layout.placements {
            if !large.contains(&placement.id.as_str()) {
                continue;
            }
            let at = placement.transform.translation.xz();
            let outcrop = layout.solids.iter().any(|area| area.contains(at));
            assert!(
                outcrop || rect_distance(layout.bounds, at) > 0.0,
                "{} {} at {at} stands in walkable ground",
                region.key(),
                placement.id.as_str()
            );
        }
    }
}
