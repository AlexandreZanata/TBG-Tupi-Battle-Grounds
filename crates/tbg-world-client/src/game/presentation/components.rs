//! Drive the articulated parts of a held weapon (string, limbs, arrow, hammer, frizzen, ramrod,
//! barrels) from its profile and the holder's authoritative stroke (ART-015-I03).

use bevy::prelude::*;

use super::{
    profile::{self, JointMotion},
    timeline,
};
use crate::assets::{ARTICULATED_JOINTS, ArticulatedJoint, ArticulatedJoints};
use crate::game::ik::RiderIkState;

/// The local transform of `joint` moved `value` of its full travel in the asset frame.
fn moved(joint: &ArticulatedJoint, motion: JointMotion, value: f32) -> Transform {
    let mut local = joint.rest;
    if value <= 0.0 {
        return local;
    }
    // Motions are authored in the asset frame; the joint's parent may be rotated.
    let to_parent = joint.parent_in_asset.inverse();
    match motion {
        JointMotion::Rotate { axis, radians } => {
            let turn = Quat::from_axis_angle((to_parent * axis).normalize(), radians * value);
            local.rotation = (turn * joint.rest.rotation).normalize();
        }
        JointMotion::Translate(offset) => local.translation += to_parent * (offset * value),
        JointMotion::Hide => {
            if value >= 0.5 {
                local.scale = Vec3::ZERO;
            }
        }
    }
    local
}

/// Runs before the hand solve so a hand parented to a moving part (the bow string) follows it.
pub(in crate::game) fn drive_components(
    riders: Query<&RiderIkState>,
    weapons: Query<&ArticulatedJoints>,
    mut transforms: Query<&mut Transform>,
) {
    for ik in &riders {
        let Some(joints) = ik.weapon_entity.and_then(|w| weapons.get(w).ok()) else {
            continue;
        };
        let profile = profile::for_weapon(ik.weapon_id);
        let values = timeline::components(profile, ik.stroke.filter(|_| !ik.stowed));
        for joint in &joints.joints {
            let Some(index) = ARTICULATED_JOINTS.iter().position(|n| *n == joint.name) else {
                continue;
            };
            let local = profile
                .joints
                .iter()
                .find(|(i, _)| *i == index)
                .map_or(joint.rest, |(_, motion)| {
                    moved(joint, *motion, values[index])
                });
            if let Ok(mut tf) = transforms.get_mut(joint.entity)
                && *tf != local
            {
                *tf = local;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_frame_motions_apply_through_a_rotated_parent() {
        let joint = ArticulatedJoint {
            name: "flint_hammer",
            entity: Entity::PLACEHOLDER,
            rest: Transform::from_xyz(0.0, 0.1, 0.0),
            // A bone rolled a quarter turn about the barrel.
            parent_in_asset: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        };
        let pull = moved(
            &joint,
            JointMotion::Translate(Vec3::new(0.0, 0.0, -0.5)),
            1.0,
        );
        assert!(
            (joint.parent_in_asset * (pull.translation - joint.rest.translation))
                .abs_diff_eq(Vec3::new(0.0, 0.0, -0.5), 1e-5)
        );
        let fall = moved(
            &joint,
            JointMotion::Rotate {
                axis: Vec3::X,
                radians: 0.6,
            },
            0.5,
        );
        let in_asset = joint.parent_in_asset * fall.rotation;
        let expected = Quat::from_rotation_x(0.3) * joint.parent_in_asset * joint.rest.rotation;
        assert!(in_asset.abs_diff_eq(expected, 1e-5));
        assert_eq!(moved(&joint, JointMotion::Hide, 1.0).scale, Vec3::ZERO);
        assert_eq!(moved(&joint, JointMotion::Hide, 0.0), joint.rest);
    }
}
