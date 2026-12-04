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

/// How far the carrying palm has moved from its shoulder placement to its eye placement, and the
/// eye placement last seen (aim basis, from the shoulder), so a view switch glides with the
/// camera instead of popping, in both directions.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct SightBlend {
    weight: f32,
    from_shoulder: Option<Vec3>,
}

impl SightBlend {
    /// Ease toward the eye placement while the view is first person, back otherwise.
    pub(super) fn step(&mut self, first_person: bool, dt: f32) {
        let goal = if first_person { 1.0 } else { 0.0 };
        self.weight += (goal - self.weight) * (1.0 - (-dt * 14.0).exp());
        if !first_person && self.weight < 0.01 {
            *self = Self::default();
        }
    }

    /// The ready palm from the shoulder, in the aim basis.
    fn ready(&mut self, profile_ready: Vec3, eye_ready: Option<Vec3>) -> Vec3 {
        if eye_ready.is_some() {
            self.from_shoulder = eye_ready;
        }
        self.from_shoulder
            .map_or(profile_ready, |eye| profile_ready.lerp(eye, self.weight))
    }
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

/// Half-frame tangents the first-person carrying palm stays within: 75 % of the default 85°
/// horizontal lens, 80 % of its 16:9 vertical, so the hand and the weapon above it stay in view.
const VIEW_X: f32 = 0.687;
const VIEW_Y: f32 = 0.412;
/// The palm never comes closer to the eye than this along the view (near plane, cheek).
const VIEW_NEAR: f32 = 0.25;
/// Share of a reload or recoil turn kept in first person: the hand is held at the frame edge, so
/// a full tip would swing the stock into the eye.
const FIRST_PERSON_TURN: f32 = 0.4;

/// First person keeps the carrying palm inside the frame around the sight line (`view`, looking
/// along -Z): an excursion that would take the weapon out of the frame (a crossbow lowered to
/// cock, a long gun tipped to load) stops at the frame's edge, so the player sees the hands work.
pub(super) fn keep_in_view(eye: Vec3, view: Quat, point: Vec3) -> Vec3 {
    let local = view.inverse() * (point - eye);
    let forward = (-local.z).max(VIEW_NEAR);
    let x = local.x.clamp(-forward * VIEW_X, forward * VIEW_X);
    let y = local.y.clamp(-forward * VIEW_Y, forward * VIEW_Y);
    eye + view * Vec3::new(x, y, -forward)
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
    sight: &mut SightBlend,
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
    let turn = turn * (1.0 - sight.weight * (1.0 - FIRST_PERSON_TURN));
    let shoulder_at = shoulder.translation();
    let eye_ready =
        eye.map(|view| rotation.inverse() * (view.eye + rotation * profile.sight - shoulder_at));
    let ready = shoulder_at + rotation * sight.ready(profile.ready, eye_ready);
    let weapon_rotation = rotation * turn_rotation(turn) * Quat::from_rotation_z(profile.roll);
    let palm_in_weapon = weapon_palm(
        weapon,
        weapon_sockets,
        "hand_primary",
        profile.palm_primary,
        parents,
        transforms,
    );
    let target = ready + rotation * offset;
    // The frame is the sight line's, not the camera's: aiming with the camera they agree, and an
    // auto-hunt aimed off to the side keeps its weapon where it is instead of pulling it inward.
    let sight_frame = rotation * Quat::from_rotation_y(std::f32::consts::PI);
    let target = eye.map_or(target, |view| {
        target.lerp(keep_in_view(view.eye, sight_frame, target), sight.weight)
    });
    let palm = Transform::from_translation(target)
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
    fn a_view_switch_glides_between_the_shoulder_and_the_eye_placements() {
        let (shoulder, eye) = (Vec3::new(-0.2, 0.0, 0.45), Vec3::new(0.1, 0.2, 0.5));
        let mut sight = super::SightBlend::default();
        assert_eq!(sight.ready(shoulder, None), shoulder);
        // Entering first person starts at the shoulder placement and settles at the eye.
        sight.step(true, 1.0 / 120.0);
        let first = sight.ready(shoulder, Some(eye));
        assert!(first.distance(shoulder) < 0.06);
        for _ in 0..120 {
            sight.step(true, 1.0 / 120.0);
        }
        assert!(sight.ready(shoulder, Some(eye)).distance(eye) < 1e-3);
        // Leaving first person glides back from the last eye placement.
        sight.step(false, 1.0 / 120.0);
        let leaving = sight.ready(shoulder, None);
        assert!(leaving.distance(eye) < 0.06);
        for _ in 0..120 {
            sight.step(false, 1.0 / 120.0);
        }
        assert_eq!(sight.ready(shoulder, None), shoulder);
    }

    #[test]
    fn first_person_excursions_stop_at_the_frame_edge() {
        let eye = Vec3::new(3.0, 2.4, -1.0);
        let view = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.2);
        let inside = eye + view * Vec3::new(0.08, -0.07, -0.55);
        assert!(super::keep_in_view(eye, view, inside).abs_diff_eq(inside, 1e-5));
        // A crossbow lowered 40 cm to cock comes back to the lower edge, at the same depth.
        let lowered = eye + view * Vec3::new(0.08, -0.47, -0.55);
        let kept = view.inverse() * (super::keep_in_view(eye, view, lowered) - eye);
        assert!((kept.y + 0.55 * super::VIEW_Y).abs() < 1e-4 && (kept.z + 0.55).abs() < 1e-4);
        // Nothing reaches behind the eye.
        let behind = view.inverse() * (super::keep_in_view(eye, view, eye + view * Vec3::Z) - eye);
        assert!(-behind.z >= super::VIEW_NEAR - 1e-5);
    }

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
