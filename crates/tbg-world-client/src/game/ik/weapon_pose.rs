//! Weapon-led primary hand (ART-015): the weapon is placed from the aim and its profile, the
//! carrying hand's palm frame is solved onto the weapon's primary palm socket, and the weapon
//! then follows the palm the arm actually reached, so it never floats out of the hand.

use super::math::{apply_two_bone_chain, compose_to_world};
use crate::{
    assets::{AimBones, ResolvedSockets},
    game::{
        presentation::{
            profile::{PalmFallback, Profile, Side},
            timeline::{turn_rotation, weapon_motion},
        },
        riders::AimTracker,
    },
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(in crate::game) enum WeaponStroke {
    /// Seconds since the aim started.
    Aim(f32),
    Release(f32),
    Reload(f32),
}

/// The bones and sockets of one arm, chosen by the profile's carrying side.
pub(super) struct Arm {
    pub upper: Entity,
    pub lower: Entity,
    pub hand: Entity,
    pub attach: &'static str,
    pub palm: &'static str,
}

pub(super) fn arm(bones: &AimBones, side: Side) -> Arm {
    match side {
        Side::Left => Arm {
            upper: bones.upperarm_l,
            lower: bones.forearm_l,
            hand: bones.hand_l,
            attach: "weapon_left",
            palm: "palm_l",
        },
        Side::Right => Arm {
            upper: bones.upperarm_r,
            lower: bones.forearm_r,
            hand: bones.hand_r,
            attach: "weapon_right",
            palm: "palm_r",
        },
    }
}

/// A socket of the weapon relative to the weapon's own frame.
pub(super) fn weapon_socket(
    weapon: Entity,
    sockets: Option<&ResolvedSockets>,
    key: &str,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Transform> {
    let entity = *sockets?.entities.get(key)?;
    let weapon_world = compose_to_world(weapon, parents, transforms)?;
    let socket_world = compose_to_world(entity, parents, transforms)?;
    Some(socket_world.reparented_to(&weapon_world))
}

/// A palm frame of the weapon in its own asset frame: the file's socket, else the profile's.
pub(super) fn weapon_palm(
    weapon: Entity,
    sockets: Option<&ResolvedSockets>,
    key: &str,
    fallback: PalmFallback,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Transform {
    if let Some(frame) = weapon_socket(weapon, sockets, key, parents, transforms) {
        return frame;
    }
    let socket = |key| weapon_socket(weapon, sockets, key, parents, transforms);
    let at = fallback
        .at
        .or_else(|| {
            fallback
                .socket
                .and_then(|key| socket(key).or_else(|| socket("grip_left")))
                .map(|t| t.translation)
        })
        .unwrap_or(Vec3::ZERO);
    Transform::from_translation(at).with_rotation(fallback.rotation)
}

/// The body's palm socket relative to its hand bone (ART-015 palm frame), if the rig has one.
pub(super) fn body_palm(
    sockets: &ResolvedSockets,
    arm: &Arm,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Transform> {
    let entity = *sockets.entities.get(arm.palm)?;
    if parents.get(entity).ok()?.parent() != arm.hand {
        return None;
    }
    transforms.get(entity).ok().copied()
}

/// Rotate `hand` so its world rotation becomes `world`, blended by `weight`.
fn orient_hand(
    hand: Entity,
    world: Quat,
    weight: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) {
    let Some(parent) = parents
        .get(hand)
        .ok()
        .and_then(|p| compose_to_world(p.parent(), parents, transforms))
    else {
        return;
    };
    let local = (parent.rotation().inverse() * world).normalize();
    if let Ok(mut tf) = transforms.get_mut(hand) {
        tf.rotation = tf.rotation.slerp(local, weight.clamp(0.0, 1.0)).normalize();
    }
}

/// Solve the arm so its palm frame lands on `palm` (world position and rotation), blended by
/// `weight`. Returns the palm frame the arm reached.
#[allow(clippy::too_many_arguments)]
pub(super) fn reach_palm(
    bones: &AimBones,
    arm: &Arm,
    body_palm: Option<Transform>,
    palm: Transform,
    pole: Vec3,
    weight: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<GlobalTransform> {
    let hand_scale = compose_to_world(arm.hand, parents, transforms)?.scale();
    // A rig without palm sockets reaches with its wrist and keeps the clip's hand rotation.
    let (wrist, hand_rotation) = match body_palm {
        Some(local) => {
            let rotation = palm.rotation * local.rotation.inverse();
            (
                palm.translation - rotation * (local.translation * hand_scale),
                Some(rotation),
            )
        }
        None => (palm.translation, None),
    };
    apply_two_bone_chain(
        arm.upper,
        arm.lower,
        arm.hand,
        wrist,
        pole,
        weight,
        bones.upperarm_len,
        bones.forearm_len,
        None,
        parents,
        transforms,
    );
    if let Some(rotation) = hand_rotation {
        orient_hand(arm.hand, rotation, weight, parents, transforms);
    }
    let hand = compose_to_world(arm.hand, parents, transforms)?;
    Some(hand * GlobalTransform::from(body_palm.unwrap_or_default()))
}

pub(super) fn aim_rotation(eye: Option<&crate::game::camera_mode::Look>, aim: &AimTracker) -> Quat {
    let pitch = eye.map_or(aim.pitch, |view| {
        (view.rotation() * Vec3::NEG_Z).y.asin().clamp(-0.94, 0.92)
    });
    Quat::from_rotation_y(aim.owner_yaw + aim.yaw) * Quat::from_rotation_x(-pitch)
}

/// Place the weapon and its carrying hand. Returns the weapon's world transform.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    bones: &AimBones,
    sockets: &ResolvedSockets,
    weapon: Entity,
    weapon_sockets: Option<&ResolvedSockets>,
    profile: &Profile,
    stroke: WeaponStroke,
    weight: f32,
    eye: Option<&crate::game::camera_mode::Look>,
    aim: &AimTracker,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<GlobalTransform> {
    let arm = arm(bones, profile.primary);
    let attach = *sockets.entities.get(arm.attach)?;
    if parents.get(weapon).ok()?.parent() != attach {
        return None;
    }
    let shoulder = compose_to_world(arm.upper, parents, transforms)?;
    let rotation = aim_rotation(eye, aim);
    let (offset, turn) = weapon_motion(profile, stroke);
    let ready = eye.map_or(shoulder.translation() + rotation * profile.ready, |view| {
        view.eye + rotation * profile.sight
    });
    let weapon_rotation = rotation * turn_rotation(turn) * Quat::from_rotation_z(profile.roll);
    let palm_in_weapon = weapon_palm(
        weapon,
        weapon_sockets,
        "hand_primary",
        profile.palm_primary,
        parents,
        transforms,
    );
    let palm = Transform::from_translation(ready + rotation * offset)
        .with_rotation(weapon_rotation * palm_in_weapon.rotation);
    let reached = reach_palm(
        bones,
        &arm,
        body_palm(sockets, &arm, parents, transforms),
        palm,
        rotation * profile.primary_elbow,
        weight,
        parents,
        transforms,
    )?;
    // The weapon follows the palm the arm reached, keeping the aimed orientation.
    let origin = reached.translation() - weapon_rotation * palm_in_weapon.translation;
    let parent = compose_to_world(attach, parents, transforms)?;
    let world = GlobalTransform::from(
        Transform::from_translation(origin)
            .with_rotation(weapon_rotation)
            .with_scale(parent.scale()),
    );
    // While the pose fades in or out the weapon blends from the clip's carry to the aim.
    let posed = world.reparented_to(&parent);
    let local = Transform {
        translation: posed.translation * weight,
        rotation: Quat::IDENTITY.slerp(posed.rotation, weight),
        scale: Vec3::ONE.lerp(posed.scale, weight),
    };
    let mut tf = transforms.get_mut(weapon).ok()?;
    *tf = local;
    Some(parent * GlobalTransform::from(local))
}

#[cfg(test)]
mod tests {
    use crate::game::presentation::profile::WEAPONS;
    use bevy::prelude::*;

    #[test]
    fn first_person_grip_stays_inside_the_horizontal_and_vertical_frame() {
        for profile in &WEAPONS.profiles {
            let grip = profile.sight;
            let horizontal = (85_f32.to_radians() * 0.5).tan();
            assert!(grip.z > 0.1 && grip.x.abs() < grip.z * horizontal);
            for aspect in [4. / 3., 16. / 9., 21. / 9.] {
                assert!(
                    grip.y.abs() < grip.z * horizontal / aspect,
                    "{}",
                    profile.key
                );
            }
        }
    }
}
