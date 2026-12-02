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
