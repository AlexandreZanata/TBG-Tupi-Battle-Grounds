//! The torso's share of a weapon pose (ART-015 V2): the chest turns toward the weapon side (an
//! archer's or a rifleman's bladed stance), the neck turns the face back to the aim and the head
//! may drop onto the stock. It runs after the aim's own spine turn and before the arms, so the
//! shoulders the arms reach from are already where the stance puts them.

use bevy::prelude::*;

use super::math::compose_to_world;
use crate::assets::AimBones;
use crate::game::{
    presentation::profile::{Side, Stance},
    riders::AimTracker,
};

/// The trunk never twists further than this from the hips for a stance (radians, ≈63°): about
/// what the thoracic and lumbar spine and the shoulder girdle give together. An aim already
/// turned past it keeps its own turn; the stance then only ever untwists.
pub(super) const TRUNK_TWIST: f32 = 1.1;

/// Shares of the chest's twist each spine joint takes, pelvis-side first.
const SPINE_SHARE: [f32; 3] = [0.2, 0.35, 0.45];

/// The stance twist that fits the trunk's budget on top of the aim's own turn.
pub(super) fn budgeted(stance: f32, aim_yaw: f32) -> f32 {
    let limit = aim_yaw.abs().max(TRUNK_TWIST);
    (aim_yaw + stance).clamp(-limit, limit) - aim_yaw
}

fn turn(
    bone: Entity,
    rotation: Quat,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) {
    let Some(basis) = parents
        .get(bone)
        .ok()
        .and_then(|p| compose_to_world(p.parent(), parents, transforms))
        .map(|g| g.rotation())
    else {
        return;
    };
    if let Ok(mut tf) = transforms.get_mut(bone) {
        tf.rotation = (basis.inverse() * rotation * basis * tf.rotation).normalize();
    }
}

/// Turn the chest, neck and head by `stance`, blended by `weight`.
pub(super) fn apply(
    bones: &AimBones,
    stance: Stance,
    weight: f32,
    aim: &AimTracker,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) {
    let twist = budgeted(stance.twist, aim.yaw) * weight;
    if twist.abs() + stance.nod.abs() * weight < 1e-4 {
        return;
    }
    for (bone, share) in [bones.spine_01, bones.spine_02, bones.spine_03]
        .into_iter()
        .zip(SPINE_SHARE)
    {
        turn(
            bone,
            Quat::from_rotation_y(twist * share),
            parents,
            transforms,
        );
    }
    turn(
        bones.neck,
        Quat::from_rotation_y(-twist * stance.head),
        parents,
        transforms,
    );
    let lateral = Quat::from_rotation_y(aim.owner_yaw + aim.yaw) * Vec3::X;
    turn(
        bones.head,
        Quat::from_axis_angle(lateral, stance.nod * weight),
        parents,
        transforms,
    );
}

/// The cheek a stock rests on, in the head bone's frame (`humanoid_v2`: -X forward, +Y up, +Z
/// left): over the jaw, below the cheekbone, on the primary hand's side.
fn cheek_on_head(side: Side) -> Vec3 {
    let right = Vec3::new(-0.06, 0.04, -0.05);
    match side {
        Side::Right => right,
        Side::Left => right * Vec3::new(1.0, 1.0, -1.0),
    }
}

/// Bend the neck, at most `max` and blended by `weight`, so the primary side's cheek comes to
/// `rest` (world). Returns the rotation it applied, so a caller that finds the head inside the
/// weapon can take back part of it.
pub(super) fn weld(
    bones: &AimBones,
    side: Side,
    rest: Vec3,
    max: f32,
    weight: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Quat {
    let (Some(neck), Some(head)) = (
        compose_to_world(bones.neck, parents, transforms),
        compose_to_world(bones.head, parents, transforms),
    ) else {
        return Quat::IDENTITY;
    };
    let pivot = neck.translation();
    let from = head.transform_point(cheek_on_head(side)) - pivot;
    let to = rest - pivot;
    let arc = Quat::from_rotation_arc(from.normalize_or(Vec3::Y), to.normalize_or(Vec3::Y));
    let (axis, angle) = arc.to_axis_angle();
    let bend = Quat::from_axis_angle(axis, angle.min(max) * weight.clamp(0.0, 1.0));
    turn(bones.neck, bend, parents, transforms);
    bend
}

/// Take back `share` of a weld's bend.
pub(super) fn unweld(
    bones: &AimBones,
    bend: Quat,
    share: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) {
    let back = Quat::IDENTITY.slerp(bend.inverse(), share.clamp(0.0, 1.0));
    turn(bones.neck, back, parents, transforms);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stance_fits_the_trunk_budget_on_top_of_the_aim() {
        // Aiming ahead, a bow stance turns the chest by its whole budget at most.
        assert!((budgeted(-1.13, 0.0) + TRUNK_TWIST).abs() < 1e-6);
        assert!((budgeted(-0.44, 0.0) + 0.44).abs() < 1e-6);
        // Aiming far to the stance's side, the trunk is already turned: no further twist.
        assert!(budgeted(-1.13, -1.6).abs() < 1e-6);
        // Aiming to the other side, the stance untwists the trunk in full.
        assert!((budgeted(-1.13, 0.9) + 1.13).abs() < 1e-6);
    }
}
