//! Prototype forest movement and camera clearance regression tests (C022).

use super::*;

#[test]

fn c022_scene_approach_is_clear_but_a_sweep_cannot_tunnel_through_a_tree() {
    let forest = Forest::load().unwrap();

    assert!(forest.clear_line(forest.start(), forest.target()));

    assert!(!forest.walkable(Vec2::new(-13.0, 1.5), Vec2::new(-10.0, 1.5), 0.36));

    assert!(!forest.walkable(Vec2::new(47.0, 0.0), Vec2::new(48.0, 0.0), 0.36));
}

#[test]

fn c022_camera_stops_above_terrain() {
    let forest = Forest::load().unwrap();

    let at = forest.start();

    let focus = Vec3::new(at.x, 1.1, at.y);

    let underground = Vec3::new(at.x, -0.5, at.y);

    let resolved = forest.camera_position(focus, underground);

    assert!(resolved.y > forest.height(at.x, at.y) + 0.25);

    assert_eq!((resolved.x, resolved.z), (at.x, at.y));
}
