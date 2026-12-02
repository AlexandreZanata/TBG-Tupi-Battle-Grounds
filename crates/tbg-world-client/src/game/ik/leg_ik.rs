//! Stirrup-locked Two-Bone Leg IK with mount torso capsule exclusion (`MOTION03`).

use bevy::prelude::*;

use super::RiderIkState;
use super::math::{apply_two_bone_chain, compose_to_world};
use crate::assets::{AimBones, ResolvedSockets};

pub(super) fn solve_legs(
    bones: &AimBones,
    ik: &mut RiderIkState,
    sockets_q: &Query<&ResolvedSockets>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> u16 {
    if ik.leg_weight <= 0.02 {
        return 0;
    }
    let (Some(saddle_entity), Some(profile)) = (ik.saddle_entity, ik.profile) else {
        return 0;
    };
    let (Ok(saddle_sockets), Some(saddle_g)) = (
        sockets_q.get(saddle_entity),
        compose_to_world(saddle_entity, parents, transforms),
    ) else {
        return 0;
    };
    let (saddle_scale, saddle_rot, _) = saddle_g.to_scale_rotation_translation();
    let uniform_s = saddle_scale.x.abs().max(0.1);
    let saddle_up = saddle_rot * Vec3::Y;
    let cap_a = saddle_g.transform_point(profile.torso_capsule_a);
    let cap_b = saddle_g.transform_point(profile.torso_capsule_b);
    let cap_r = profile.torso_capsule_radius * uniform_s;
    let ankle_lift = saddle_up * 0.065;
    let mut solved = 0;

    if let Some(&stirrup_l) = saddle_sockets.entities.get("stirrup_left")
        && let Some(target_g) = compose_to_world(stirrup_l, parents, transforms)
    {
        let tread_pos = target_g.translation();
        ik.debug_stirrup_l = Some(tread_pos);
        let pole_l = saddle_rot * profile.knee_pole_hint;
        if apply_two_bone_chain(
            bones.thigh_l,
            bones.shin_l,
            bones.foot_l,
            tread_pos + ankle_lift,
            pole_l,
            ik.leg_weight,
            bones.thigh_len,
            bones.shin_len,
            Some((cap_a, cap_b, cap_r, 1.0)),
            parents,
            transforms,
        ) {
            solved += 1;
        }
    }

    if let Some(&stirrup_r) = saddle_sockets.entities.get("stirrup_right")
        && let Some(target_g) = compose_to_world(stirrup_r, parents, transforms)
    {
        let tread_pos = target_g.translation();
        ik.debug_stirrup_r = Some(tread_pos);
        let pole_r = saddle_rot
            * Vec3::new(
                -profile.knee_pole_hint.x,
                profile.knee_pole_hint.y,
                profile.knee_pole_hint.z,
            );
        if apply_two_bone_chain(
            bones.thigh_r,
            bones.shin_r,
            bones.foot_r,
            tread_pos + ankle_lift,
            pole_r,
            ik.leg_weight * ik.right_leg_factor,
            bones.thigh_len,
            bones.shin_len,
            Some((cap_a, cap_b, cap_r, -1.0)),
            parents,
            transforms,
        ) {
            solved += 1;
        }
    }
    solved
}
