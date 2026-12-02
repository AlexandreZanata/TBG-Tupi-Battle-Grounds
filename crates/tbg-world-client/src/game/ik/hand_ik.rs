//! Off-Hand Weapon forend & Saddle-Horn Two-Bone IK (`MOTION06`, `MOTION12`).

use bevy::prelude::*;

use super::{
    OffhandTarget, RiderIkState,
    math::{apply_two_bone_chain, compose_to_world},
};
use crate::assets::{AimBones, ResolvedSockets};

pub(super) fn solve_offhand(
    bones: &AimBones,
    palm: Entity,
    ik: &mut RiderIkState,
    sockets_q: &Query<&ResolvedSockets>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> u16 {
    if ik.offhand_weight <= 0.02 {
        return 0;
    }
    let Some(chest_g) = compose_to_world(bones.spine_03, parents, transforms) else {
        return 0;
    };
    let (_, chest_rot, _) = chest_g.to_scale_rotation_translation();

    let (target_pos, elbow_pole) = match ik.offhand_target {
        OffhandTarget::None => return 0,
        OffhandTarget::WeaponForend => {
            let Some(weapon_entity) = ik.weapon_entity else {
                return 0;
            };
            let Ok(weapon_sockets) = sockets_q.get(weapon_entity) else {
                return 0;
            };
            let Some(&grip_l) = weapon_sockets.entities.get("grip_left") else {
                return 0;
            };
            let Some(grip_g) = compose_to_world(grip_l, parents, transforms) else {
                return 0;
            };
            // Cradle forend cleanly from below (elbow inward-downward).
            (
                grip_g.transform_point(
                    ik.reload
                        .map_or(Vec3::ZERO, |(id, phase)| reload_offset(id, phase)),
                ),
                chest_rot * Vec3::new(0.45, -0.82, -0.35),
            )
        }
        OffhandTarget::SaddleHorn => {
            let Some(saddle_entity) = ik.saddle_entity else {
                return 0;
            };
            let Ok(saddle_sockets) = sockets_q.get(saddle_entity) else {
                return 0;
            };
            let Some(&horn_entity) = saddle_sockets.entities.get("saddle_horn") else {
                return 0;
            };
            let Some(horn_g) = compose_to_world(horn_entity, parents, transforms) else {
                return 0;
            };
            // Relaxed left elbow resting naturally outward/downward above saddle horn.
            (
                horn_g.translation(),
                chest_rot * Vec3::new(0.62, -0.58, -0.45),
            )
        }
    };

    ik.debug_grip_l = Some(target_pos);
    // The authored grip is inside the palm, distal to the hand bone origin at the wrist.
    if apply_two_bone_chain(
        bones.upperarm_l,
        bones.forearm_l,
        palm,
        target_pos,
        elbow_pole,
        ik.offhand_weight,
        bones.upperarm_len,
        bones.forearm_len,
        None,
        parents,
        transforms,
    ) {
        1
    } else {
        0
    }
}

/// The palm follows a closed path relative to the live foregrip and settles on it at both ends.
fn reload_offset(weapon: u8, phase: f32) -> Vec3 {
    let knots = match weapon {
        0 => [
            Vec3::new(0.015, 0.085, 0.11),
            Vec3::new(0.02, 0.09, -0.17),
            Vec3::new(0.045, 0.13, -0.07),
        ],
        1 => [
            Vec3::new(0.04, 0.075, -0.09),
            Vec3::new(0.03, 0.11, 0.21),
            Vec3::new(0.045, 0.07, 0.025),
        ],
        3 => [
            Vec3::new(0.02, -0.04, -0.10),
            Vec3::new(0.01, 0.06, -0.08),
            Vec3::new(0.016, 0.02, 0.03),
        ],
        4 => return Vec3::ZERO,
        5 => [
            Vec3::new(0.04, 0.07, -0.10),
            Vec3::new(0.015, 0.12, 0.15),
            Vec3::new(0.02, 0.05, 0.045),
        ],
        _ => [
            Vec3::new(0.05, 0.065, -0.14),
            Vec3::new(0.035, 0.12, -0.07),
            Vec3::new(0.015, 0.08, 0.14),
        ],
    };
    let path = [Vec3::ZERO, knots[0], knots[1], knots[2], Vec3::ZERO];
    let pos = phase.clamp(0.0, 1.0) * 4.0;
    let i = (pos as usize).min(3);
    let t = pos - i as f32;
    path[i].lerp(path[i + 1], t * t * (3.0 - 2.0 * t))
}
