//! Unit tests for analytical two-bone IK bounds and mount torso capsule exclusion.

use bevy::prelude::Vec3;

use super::math::{push_outside_capsule, solve_two_bone_positions};

#[test]
fn two_bone_ik_reaches_target_within_bounds_and_clamps_overextension() {
    let root = Vec3::new(0.0, 1.0, 0.0);
    let l1 = 0.44;
    let l2 = 0.42;
    let pole = Vec3::new(0.6, 0.0, 0.8);

    let target = Vec3::new(0.25, 0.45, 0.20);
    let (mid, tip) = solve_two_bone_positions(root, target, pole, l1, l2);
    assert!(mid.is_finite() && tip.is_finite());
    assert!((mid.distance(root) - l1).abs() < 1e-3);
    assert!((tip.distance(mid) - l2).abs() < 1e-3);
    assert!(tip.distance(target) < 1e-3);

    let far = Vec3::new(0.0, -5.0, 0.0);
    let (far_mid, far_tip) = solve_two_bone_positions(root, far, pole, l1, l2);
    assert!(far_mid.is_finite() && far_tip.is_finite());
    assert!(far_tip.distance(root) <= (l1 + l2) * 0.99);
}

#[test]
fn torso_exclusion_capsule_pushes_penetrating_knee_outward() {
    let a = Vec3::new(0.0, 0.0, -0.25);
    let b = Vec3::new(0.0, 0.0, 0.25);
    let radius = 0.30;
    let inside_left = Vec3::new(0.10, 0.0, 0.0);
    let cleared = push_outside_capsule(inside_left, a, b, radius, 1.0);
    assert!(
        cleared.x >= radius - 1e-3,
        "knee must clear left torso flank"
    );

    let degenerate = Vec3::new(0.0, 0.0, 0.0);
    let cleared_deg = push_outside_capsule(degenerate, a, b, radius, -1.0);
    assert!(cleared_deg.is_finite());
    assert!(cleared_deg.length() >= radius - 1e-3);
}
