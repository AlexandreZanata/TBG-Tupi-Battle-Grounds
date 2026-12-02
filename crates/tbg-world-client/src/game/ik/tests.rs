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

#[test]
fn per_mount_clearance_increases_from_raptor_to_carnotaurus_to_ankylosaurus() {
    use crate::game::mount_profile::MountProfile;

    assert!(
        MountProfile::CARNOTAURUS.torso_capsule_radius > MountProfile::RAPTOR.torso_capsule_radius
    );
    assert!(
        MountProfile::ANKYLOSAURUS.torso_capsule_radius
            > MountProfile::CARNOTAURUS.torso_capsule_radius
    );
    assert!(MountProfile::CARNOTAURUS.seat_offset.y > MountProfile::RAPTOR.seat_offset.y);
    assert!(MountProfile::ANKYLOSAURUS.seat_offset.y > MountProfile::CARNOTAURUS.seat_offset.y);
}

#[test]
fn thigh_and_shin_midpoints_stay_outside_mount_torso_capsule() {
    let a = Vec3::new(0.0, -0.34, -0.22);
    let b = Vec3::new(0.0, -0.30, 0.24);
    let radius = 0.405;
    let dist_to_segment = |p: Vec3| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        p.distance(a + ab * t)
    };
    let hip = Vec3::new(0.18, 0.05, 0.0);
    let knee_in = Vec3::new(0.28, -0.25, 0.22);
    let ankle = Vec3::new(0.32, -0.58, 0.14);
    let thigh_mid = hip.lerp(knee_in, 0.48);
    let shin_mid = knee_in.lerp(ankle, 0.45);
    let cleared_thigh = push_outside_capsule(thigh_mid, a, b, radius, 1.0);
    let cleared_shin = push_outside_capsule(shin_mid, a, b, radius, 1.0);
    assert!(
        dist_to_segment(cleared_thigh) >= radius - 1e-3,
        "thigh midpoint must clear wide mount barrel capsule"
    );
    assert!(
        dist_to_segment(cleared_shin) >= radius - 1e-3,
        "shin midpoint must clear wide mount barrel capsule"
    );
    assert!(
        cleared_thigh.x > thigh_mid.x,
        "left-side push moves thigh outward laterally"
    );
}

#[test]
fn switching_to_a_clip_authored_weapon_discards_right_arm_cache_on_a_skipped_lod_frame() {
    use super::{MotionPerfStats, RiderIkState, WeaponStroke, solve_rider_ik};
    use crate::{
        assets::AimBones,
        game::{riders::AimTracker, secondary_motion::AnimLodTier},
    };
    use bevy::prelude::*;

    let mut app = App::new();
    app.init_resource::<Time>()
        .init_resource::<MotionPerfStats>()
        .add_systems(Update, solve_rider_ik);

    let left = app.world_mut().spawn(Transform::IDENTITY).id();
    let authored = Quat::from_rotation_x(0.18);
    let right = app
        .world_mut()
        .spawn(Transform::from_rotation(authored))
        .id();
    let weapon = app
        .world_mut()
        .spawn(Transform::from_xyz(0.05, 0.0, 0.0))
        .id();
    let unused = Entity::PLACEHOLDER;
    let bones = AimBones {
        pelvis: unused,
        spine_01: unused,
        spine_02: unused,
        spine_03: unused,
        clavicle_l: unused,
        clavicle_r: unused,
        neck: unused,
        head: unused,
        thigh_l: unused,
        shin_l: unused,
        foot_l: unused,
        thigh_r: unused,
        shin_r: unused,
        foot_r: unused,
        upperarm_l: left,
        forearm_l: unused,
        hand_l: unused,
        upperarm_r: right,
        forearm_r: unused,
        hand_r: unused,
        thigh_len: 0.4,
        shin_len: 0.4,
        upperarm_len: 0.3,
        forearm_len: 0.25,
    };
    let offset = Quat::from_rotation_z(0.36);
    let rider = app
        .world_mut()
        .spawn((
            bones,
            AimTracker::default(),
            RiderIkState {
                lod: AnimLodTier::Mid,
                detail: 1.0,
                weapon_id: 0,
                weapon_entity: Some(weapon),
                stroke: Some(WeaponStroke::Aim),
                cached_changes: Some([offset; 8]),
                cached_right_weapon: Some((weapon, 3)),
                adjusted_weapon: Some(weapon),
                ..default()
            },
        ))
        .id();

    // Mid LOD alternates procedural and cached frames. The unaffected left hand still uses the cache.
    app.update();
    assert!(
        app.world()
            .get::<Transform>(left)
            .unwrap()
            .rotation
            .abs_diff_eq(offset, 1e-6)
    );
    assert_eq!(
        app.world().get::<Transform>(right).unwrap().rotation,
        authored
    );
    assert_eq!(
        *app.world().get::<Transform>(weapon).unwrap(),
        Transform::IDENTITY
    );
    assert!(
        app.world()
            .get::<RiderIkState>(rider)
            .unwrap()
            .cached_right_weapon
            .is_none()
    );
    app.update();
    assert_eq!(
        app.world().get::<Transform>(right).unwrap().rotation,
        authored
    );
}
