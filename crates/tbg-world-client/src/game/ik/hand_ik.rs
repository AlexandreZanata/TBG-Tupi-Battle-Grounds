//! Off-Hand Weapon forend & Saddle-Horn Two-Bone IK (`MOTION06`, `MOTION12`).

use bevy::prelude::*;

use super::RiderIkState;
use super::math::{apply_two_bone_chain, compose_to_world};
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
    let Some(weapon_entity) = ik.weapon_entity else {
        return 0;
    };
    let (Ok(weapon_sockets), Some(chest_g)) = (
        sockets_q.get(weapon_entity),
        compose_to_world(bones.spine_03, parents, transforms),
    ) else {
        return 0;
    };
    let Some(&grip_l) = weapon_sockets.entities.get("grip_left") else {
        return 0;
    };
    let Some(grip_g) = compose_to_world(grip_l, parents, transforms) else {
        return 0;
    };

    let target_pos = grip_g.translation();
    ik.debug_grip_l = Some(target_pos);
    let (_, chest_rot, _) = chest_g.to_scale_rotation_translation();
    let elbow_pole = chest_rot * Vec3::new(0.45, -0.82, -0.35);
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
