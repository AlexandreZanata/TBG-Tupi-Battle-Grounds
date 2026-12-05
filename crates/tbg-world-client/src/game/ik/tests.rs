//! Unit tests for analytical two-bone IK bounds and mount torso capsule exclusion.

use bevy::prelude::Vec3;

use super::clearance::Flank;
use super::math::solve_two_bone_positions;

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

/// ADR-0049: each starter line's forms are separate models measured on their own; the seat and
/// the barrel the rider's legs clear grow from young to alpha, and the Triceratops is wider.
#[test]
fn starter_forms_grow_their_seat_and_clearance_from_young_to_alpha() {
    use crate::game::mount_profile::MountProfile as P;

    for line in [
        [
            P::PARASAUROLOPHUS_YOUNG,
            P::PARASAUROLOPHUS_ADULT,
            P::PARASAUROLOPHUS_ALPHA,
        ],
        [
            P::TRICERATOPS_YOUNG,
            P::TRICERATOPS_ADULT,
            P::TRICERATOPS_ALPHA,
        ],
    ] {
        for pair in line.windows(2) {
            assert!(pair[1].base_seat_m > pair[0].base_seat_m);
            assert!(pair[1].torso_capsule_radius > pair[0].torso_capsule_radius);
            assert!(pair[1].seat_offset.y > pair[0].seat_offset.y);
            assert_ne!(pair[1].saddle_asset, pair[0].saddle_asset);
        }
    }
    for (para, tri) in [
        (P::PARASAUROLOPHUS_YOUNG, P::TRICERATOPS_YOUNG),
        (P::PARASAUROLOPHUS_ALPHA, P::TRICERATOPS_ALPHA),
    ] {
        assert!(tri.torso_capsule_radius > para.torso_capsule_radius);
    }
}

#[test]
fn both_legs_clear_the_thigh_and_shin_without_pulling_the_boot_off_the_stirrup() {
    for side in [-1.0, 1.0] {
        let flank = Flank {
            a: Vec3::new(0.0, -0.37, -0.19),
            b: Vec3::new(0.0, -0.37, 0.19),
            radius: 0.26,
            outward: Vec3::X * side,
        };
        let hip = Vec3::new(0.14 * side, 0.16, 0.0);
        let tread = Vec3::new(0.37 * side, -0.56, 0.03);
        let pole = Vec3::Z;
        let (blocked, _) = solve_two_bone_positions(hip, tread, pole, 0.42, 0.40);
        assert!(flank.leg_gap(hip, blocked, tread) < 0.0);

        let (knee, ankle) = flank.place_leg(hip, tread, pole, 0.42, 0.40);
        assert!(flank.leg_gap(hip, knee, ankle) >= -1e-5);
        assert!(ankle.distance(tread) < 1e-5);
        assert!((hip.distance(knee) - 0.42).abs() < 1e-5);
        assert!((knee.distance(ankle) - 0.40).abs() < 1e-5);
    }
}

#[test]
fn leaving_the_weapon_pose_discards_the_right_arm_cache_on_a_skipped_lod_frame() {
    use super::{MotionPerfStats, RiderIkState, solve_rider_ik};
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
        wrist_rest: [Quat::IDENTITY; 2],
        arm_poles: [[Vec3::ZERO; 2]; 2],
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
                // Aim ended: nothing drives the arms any more.
                stroke: None,
                cached_changes: Some([offset; super::JOINTS]),
                cached_pose_weapon: Some((weapon, 3)),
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
            .cached_pose_weapon
            .is_none()
    );
    app.update();
    assert_eq!(
        app.world().get::<Transform>(right).unwrap().rotation,
        authored
    );
}

#[test]
fn transition_clocks_keep_rest_plus_pose_coupled_and_ease_offhand_smoothly() {
    use super::RiderIkState;
    use crate::game::{ik::WeaponStroke, presentation::profile};
    use bevy::prelude::Entity;

    let prof = profile::for_weapon(2); // carbine
    let mut ik = RiderIkState {
        weapon_entity: Some(Entity::from_bits(42)),
        weapon_id: 2,
        offhand_target_weight: 1.0,
        ..Default::default()
    };
    let dt = 1.0 / 60.0;
    // Settle into rest carry.
    for _ in 0..30 {
        ik.tick_clocks(prof, false, dt);
    }
    assert!((ik.rest_weight() - 1.0).abs() < 1e-5);
    assert_eq!(ik.pose_weight(), 0.0);
    assert!((ik.offhand_weight - 1.0).abs() < 1e-5);

    // Enter stroke then release: carry_weight stays 1.0 so rest_weight + pose_weight == 1.0
    // on every frame, never leaking the unposed clip mid-transition.
    ik.stroke = Some(WeaponStroke::Aim(0.5));
    for _ in 0..20 {
        ik.tick_clocks(prof, true, dt);
        assert!((ik.rest_weight() + ik.pose_weight() - 1.0).abs() < 1e-5);
    }
    assert!((ik.pose_weight() - 1.0).abs() < 1e-5);

    ik.stroke = None;
    for _ in 0..30 {
        ik.tick_clocks(prof, false, dt);
        assert!((ik.rest_weight() + ik.pose_weight() - 1.0).abs() < 1e-5);
    }
    assert!((ik.rest_weight() - 1.0).abs() < 1e-5);

    // Releasing offhand eases down smoothly instead of dropping in one frame.
    ik.offhand_target_weight = 0.0;
    ik.tick_clocks(prof, false, dt);
    assert!(ik.offhand_weight > 0.9 && ik.offhand_weight < 1.0);
}
