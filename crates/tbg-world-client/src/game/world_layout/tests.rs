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
