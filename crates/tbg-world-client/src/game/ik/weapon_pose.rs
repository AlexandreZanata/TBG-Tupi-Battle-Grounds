//! Upper-body strokes for the pistol, drawn bow and heavy musket on both locomotion rigs.

use super::math::{apply_two_bone_chain, compose_to_world};
use crate::{
    assets::{AimBones, ResolvedSockets},
    game::riders::AimTracker,
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(in crate::game) enum WeaponStroke {
    Aim,
    Release(f32),
    Reload(f32),
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Offsets are artist-space metres in the aim basis. The foregrip is solved separately.
fn stroke_pose(slot: u8, stroke: WeaponStroke) -> (Vec3, f32) {
    let release = match stroke {
        WeaponStroke::Release(t) => (-7.0 * t).exp() * (1.0 - t),
        _ => 0.0,
    };
    let loading = match stroke {
        WeaponStroke::Reload(t) => (std::f32::consts::PI * t).sin(),
        _ => 0.0,
    };
    match slot {
        3 => (
            Vec3::new(0.075, -0.075 - loading * 0.12, 0.34 - release * 0.09),
            0.08 + release * 0.19,
        ),
        4 => {
            let nock = match stroke {
                WeaponStroke::Reload(t) => smooth(t / 0.45) * (1.0 - smooth((t - 0.52) / 0.48)),
                _ => 0.0,
            };
            (
                Vec3::new(
                    0.055 - 0.085 * loading,
                    0.045 - 0.20 * loading,
                    0.075 + 0.25 * nock - 0.085 * release,
                ),
                -0.075,
            )
        }
        _ => (
            Vec3::new(0.045, -0.012 - loading * 0.105, 0.18 - 0.10 * release),
            -0.025 + release * 0.035,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    bones: &AimBones,
    sockets: &ResolvedSockets,
    weapon: Entity,
    slot: u8,
    stroke: WeaponStroke,
    aim: &AimTracker,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> bool {
    let Some(&palm) = sockets.entities.get("weapon_right") else {
        return false;
    };
    if !parents
        .get(weapon)
        .is_ok_and(|parent| parent.parent() == palm)
    {
        return false;
    }
    let Some(shoulder) = compose_to_world(bones.upperarm_r, parents, transforms) else {
        return false;
    };
    let rotation =
        Quat::from_rotation_y(aim.owner_yaw + aim.yaw) * Quat::from_rotation_x(-aim.pitch);
    let (offset, roll) = stroke_pose(slot, stroke);
    let reach = shoulder.translation() + rotation * offset;
    apply_two_bone_chain(
        bones.upperarm_r,
        bones.forearm_r,
        palm,
        reach,
        rotation * Vec3::new(-0.55, -0.72, -0.26),
        1.0,
        bones.upperarm_len,
        bones.forearm_len,
        None,
        parents,
        transforms,
    );
    let Some(hand) = compose_to_world(palm, parents, transforms) else {
        return false;
    };
    // The warbow's riser stays up as the string hand releases and retrieves the next arrow.
    let grip = if slot == 4 {
        shoulder.translation() + rotation * stroke_pose(4, WeaponStroke::Aim).0
    } else {
        hand.translation()
    };
    let world = GlobalTransform::from(
        Transform::from_translation(grip)
            .with_rotation(rotation * Quat::from_rotation_z(roll))
            .with_scale(hand.scale()),
    );
    if let Ok(mut tf) = transforms.get_mut(weapon) {
        *tf = world.reparented_to(&hand);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bow_nocks_forward_and_recovers_the_draw_while_the_riser_remains_supported() {
        let (ready, _) = stroke_pose(4, WeaponStroke::Aim);
        let (nock, _) = stroke_pose(4, WeaponStroke::Reload(0.5));
        let (finish, _) = stroke_pose(4, WeaponStroke::Reload(1.));
        assert!(nock.z > ready.z + 0.20 && nock.y < ready.y - 0.12);
        assert!(ready.distance(finish) < 0.001);
        assert!(stroke_pose(4, WeaponStroke::Release(0.)).0.z < ready.z);
    }
}
