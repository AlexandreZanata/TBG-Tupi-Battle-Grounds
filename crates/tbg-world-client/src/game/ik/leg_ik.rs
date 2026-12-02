//! Keep both stirrups planted with a mount-specific flank clearance envelope.

use bevy::prelude::*;

use super::RiderIkState;
use super::clearance::Flank;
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
    let (Some(saddle), Some(profile)) = (ik.saddle_entity, ik.profile) else {
        return 0;
    };
    let (Ok(sockets), Some(frame)) = (
        sockets_q.get(saddle),
        compose_to_world(saddle, parents, transforms),
    ) else {
        return 0;
    };
    let (scale, rotation, _) = frame.to_scale_rotation_translation();
    let radius = profile.torso_capsule_radius * scale.x.abs().max(0.1);
    let a = frame.transform_point(profile.torso_capsule_a);
    let b = frame.transform_point(profile.torso_capsule_b);
    let ankle_lift = rotation * Vec3::Y * 0.065;
    let mut solved = 0;

    for (name, side, thigh, shin, foot, weight, debug) in [
        (
            "stirrup_left",
            1.0,
            bones.thigh_l,
            bones.shin_l,
            bones.foot_l,
            ik.leg_weight,
            &mut ik.debug_stirrup_l,
        ),
        (
            "stirrup_right",
            -1.0,
            bones.thigh_r,
            bones.shin_r,
            bones.foot_r,
            ik.leg_weight * ik.right_leg_factor,
            &mut ik.debug_stirrup_r,
        ),
    ] {
        let Some(target) = sockets
            .entities
            .get(name)
            .and_then(|&entity| compose_to_world(entity, parents, transforms))
        else {
            continue;
        };
        let tread = target.translation();
        *debug = Some(tread);
        let pole = rotation * (profile.knee_pole_hint * Vec3::new(side, 1.0, 1.0));
        let flank = Flank {
            a,
            b,
            radius,
            outward: rotation * Vec3::X * side,
        };
        solved += u16::from(apply_two_bone_chain(
            thigh,
            shin,
            foot,
            tread + ankle_lift,
            pole,
            weight,
            bones.thigh_len,
            bones.shin_len,
            Some(flank),
            parents,
            transforms,
        ));
    }
    solved
}
