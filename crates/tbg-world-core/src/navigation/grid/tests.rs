//! Navigation grid obstacle & string-pull routing unit tests.

use super::super::walk::line_clear;
use super::*;

#[test]
fn the_grid_matches_the_exact_footprint_test_everywhere() {
    let catalog = crate::navigation::tests::catalog();
    for key in ["outer-forest", "capital"] {
        let region = catalog.region(key).unwrap();
        for extent in [40, 67, 150] {
            let grid = NavGrid::build(region, extent);
            for z in 0..grid.height {
                for x in 0..grid.width {
                    let exact = region.is_walkable(grid.center((x, z)), extent);
                    assert_eq!(grid.is_free((x, z), &[]), exact, "{key} {extent} {x} {z}");
                }
            }
        }
    }
}

#[test]
fn routes_around_an_obstacle_with_straight_legs() {
    let catalog = crate::navigation::tests::catalog();
    let forest = catalog.region("outer-forest").unwrap();
    let extent = catalog.mount().footprint_half_extent_cm();
    let grid = NavGrid::build(forest, extent);
    // The first authored obstacle spans x -2500..-1950, z 800..1550.
    let from = Position::new(-2900, 1150);
    let to = Position::new(-1500, 1150);
    assert!(!line_clear(forest, extent, from, to, &[], 0));
    let route = grid.route(forest, from, to).unwrap();
    assert_eq!(route.last(), Some(&to));
    assert!(route.len() >= 2, "the route turns around the obstacle");
    let mut anchor = from;
    for point in route {
        assert!(line_clear(forest, extent, anchor, point, &[], 0));
        anchor = point;
    }
}
