//! Off-Hand Weapon forend & Saddle-Horn Two-Bone IK (`MOTION06`, `MOTION12`).

use bevy::prelude::*;

use super::{
    OffhandTarget, RiderIkState,
    math::{apply_two_bone_chain, compose_to_world},
};
use crate::assets::{AimBones, ResolvedSockets};

pub(super) fn solve_offhand(
    bones: &AimBones,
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
                grip_g.translation(),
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
    if apply_two_bone_chain(
        bones.upperarm_l,
        bones.forearm_l,
        bones.hand_l,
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
