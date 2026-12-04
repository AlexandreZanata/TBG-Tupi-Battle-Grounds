//! The unused weapon's mounted rest carry (rider rest fix): while its holder rides with no stroke,
//! a weapon whose profile gives a `rest` is carried there instead of lying across the lap where
//! the riding clip's hand holds it. Its carrying arm reaches the palm that holds the weapon there,
//! with the grip the aim uses, and the weapon is carried by the palm the arm actually reached, so
//! it never floats out of the hand. The weapon-led pose fades in and out over it.

use bevy::prelude::*;

use super::arm::{ArmMemory, Recall, reach_palm};
use super::hand_ik::rest_elbow_pole;
use super::math::compose_to_world;
use super::weapon_pose::{arm, blend, body_palm, grip_world, weapon_palm};
use crate::assets::{AimBones, ResolvedSockets};
use crate::game::presentation::profile::{Profile, RestCarry};

/// Below this weight the rest carry is out and the weapon hangs on its socket as authored.
pub(super) const REST_MIN: f32 = 0.002;

/// The rider and the weapon one rest carry moves.
pub(super) struct Carrier<'a> {
    pub bones: &'a AimBones,
    pub body: &'a ResolvedSockets,
    pub weapon: Entity,
    pub weapon_sockets: Option<&'a ResolvedSockets>,
}

/// Carries the weapon at `rest` by `weight`; returns the weapon's local transform on its attach
/// socket, which the weapon-led pose blends from while it fades in or out.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    carrier: &Carrier,
    profile: &Profile,
    rest: &RestCarry,
    weight: f32,
    memory: &mut ArmMemory,
    step: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Transform> {
    let socket = compose_to_world(
        *carrier.body.entities.get(rest.at.as_str())?,
        parents,
        transforms,
    )?;
    let primary = arm(carrier.bones, profile.primary);
    let attach = *carrier.body.entities.get(primary.attach)?;
    let palm_in_weapon = weapon_palm(
        carrier.weapon,
        carrier.weapon_sockets,
        "hand_primary",
        profile.palm_primary,
        parents,
        transforms,
    );
    // The weapon frame the rest asks for: turned in the socket's frame, its primary palm at the
    // offset.
    let rotation = (socket.rotation() * rest.rotation).normalize();
    let at = socket.transform_point(rest.offset) - rotation * palm_in_weapon.translation;
    let placed = GlobalTransform::from(Transform::from_translation(at).with_rotation(rotation));
    let target = Transform::from_translation(placed.transform_point(palm_in_weapon.translation))
        .with_rotation(rotation * palm_in_weapon.rotation);
    let pole = rest_elbow_pole(carrier.bones, &primary, parents, transforms)?;
    let grip = grip_world(&profile.palm_primary, &palm_in_weapon, &placed);
    let reached = reach_palm(
        &primary,
        body_palm(carrier.body, &primary, parents, transforms),
        target,
        grip.as_ref(),
        pole,
        weight,
        Some(Recall { memory, step }),
        parents,
        transforms,
    )?;
    // The weapon is carried by the palm the arm reached, turned with it round the grip; the
    // attach socket hangs from that hand, so it is read after the arm moved.
    let attach_world = compose_to_world(attach, parents, transforms)?;
    let (_, palm_rotation, palm_at) = reached.palm.to_scale_rotation_translation();
    let palm_now =
        GlobalTransform::from(Transform::from_translation(palm_at).with_rotation(palm_rotation));
    let world =
        palm_now * GlobalTransform::from(reached.target.compute_affine().inverse()) * placed;
    let local = blend(
        Transform::IDENTITY,
        world.reparented_to(&attach_world),
        weight,
    );
    *transforms.get_mut(carrier.weapon).ok()? = local;
    Some(local)
}
