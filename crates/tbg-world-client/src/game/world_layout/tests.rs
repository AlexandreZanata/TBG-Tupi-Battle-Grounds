//! Unit tests for deterministic world dressing placement invariants.

use super::*;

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
        assert!(
            layout.paths.is_empty() || rim > 0,
            "{} has bare route rims",
            region.key()
        );
    }
}
