//! Support hand on the weapon (ART-015) and the relaxed hand on the saddle horn (`MOTION06`,
//! `MOTION12`). The support hand follows its profile's keys between weapon and body sockets.

use bevy::prelude::*;

use super::{
    OffhandTarget, RiderIkState,
    math::{apply_two_bone_chain, compose_to_world},
    weapon_pose::{Arm, arm, body_palm, reach_palm, weapon_palm, weapon_socket},
};
use crate::assets::{AimBones, ResolvedSockets};
use crate::game::presentation::{
    hands::HandPose,
    profile::{HandKey, Profile, Side},
    timeline::{support, support_pose, timeline},
};

/// What the support solve did: active chains, the palm it aimed for, and its hand pose.
#[derive(Default)]
pub(super) struct Support {
    pub chains: u16,
    pub goal: Option<Vec3>,
    pub reached: Option<Vec3>,
    pub pose: Option<(Side, HandPose)>,
}

/// World position of a support key's anchor: a weapon socket, or `body.<socket>` of the holder.
#[allow(clippy::too_many_arguments)]
fn anchor(
    key: &HandKey,
    weapon: Entity,
    weapon_world: &GlobalTransform,
    weapon_sockets: Option<&ResolvedSockets>,
    body: &ResolvedSockets,
    resting: Vec3,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Vec3 {
    let at = if let Some(name) = key.at.strip_prefix("body.") {
        body.entities
            .get(name)
            .and_then(|e| compose_to_world(*e, parents, transforms))
            .map(|g| g.translation())
    } else {
        weapon_socket(weapon, weapon_sockets, &key.at, parents, transforms)
            .map(|local| weapon_world.transform_point(local.translation))
            // The primary palm is the weapon's origin when the file has no palm socket.
            .or_else(|| (key.at == "hand_primary").then(|| weapon_world.translation()))
    };
    // A socket the weapon does not export keeps the hand at its resting grip.
    at.unwrap_or(resting) + weapon_world.rotation() * key.offset
}

#[allow(clippy::too_many_arguments)]
pub(super) fn solve_offhand(
    bones: &AimBones,
    body: Option<&ResolvedSockets>,
    ik: &mut RiderIkState,
    profile: &Profile,
    weapon_world: Option<GlobalTransform>,
    sockets_q: &Query<&ResolvedSockets>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Support {
    if ik.offhand_weight <= 0.02 {
        return Support::default();
    }
    match ik.offhand_target {
        OffhandTarget::None => Support::default(),
        OffhandTarget::SaddleHorn => saddle_horn(bones, body, ik, sockets_q, parents, transforms),
        OffhandTarget::WeaponForend => {
            let (Some(weapon), Some(body)) = (ik.weapon_entity, body) else {
                return Support::default();
            };
            let Some(weapon_world) =
                weapon_world.or_else(|| compose_to_world(weapon, parents, transforms))
            else {
                return Support::default();
            };
            let weapon_sockets = sockets_q.get(weapon).ok();
            let side = match profile.primary {
                Side::Left => Side::Right,
                Side::Right => Side::Left,
            };
            let arm = arm(bones, side);
            let resting = weapon_palm(
                weapon,
                weapon_sockets,
                "hand_support",
                profile.palm_support,
                parents,
                transforms,
            );
            let resting_at = weapon_world.transform_point(resting.translation);
            let rotation = weapon_world.rotation() * resting.rotation;
            let stroke = ik.stroke.filter(|_| !ik.stowed);
            let keyed = stroke
                .and_then(|stroke| timeline(profile, stroke))
                .and_then(|(timeline, t)| {
                    support(timeline, t).filter(|_| !timeline.support.is_empty())
                });
            let (goal, pose) = match keyed {
                Some((from, to, s)) => {
                    let place = |key| {
                        anchor(
                            key,
                            weapon,
                            &weapon_world,
                            weapon_sockets,
                            body,
                            resting_at,
                            parents,
                            transforms,
                        )
                    };
                    (place(from).lerp(place(to), s), support_pose(from, to, s))
                }
                None => (resting_at, profile.grip_support),
            };
            let pole = weapon_world.rotation() * profile.support_elbow;
            let reached = place_support(
                bones,
                &arm,
                body,
                Transform::from_translation(goal).with_rotation(rotation),
                pole,
                ik.offhand_weight,
                parents,
                transforms,
            );
            Support {
                chains: u16::from(reached.is_some()),
                goal: Some(goal),
                reached,
                pose: Some((side, pose)),
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn place_support(
    bones: &AimBones,
    arm: &Arm,
    body: &ResolvedSockets,
    palm: Transform,
    pole: Vec3,
    weight: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Vec3> {
    let local = body_palm(body, arm, parents, transforms);
    reach_palm(bones, arm, local, palm, pole, weight, parents, transforms).map(|g| g.translation())
}

/// Relaxed left hand resting on the saddle horn while riding.
fn saddle_horn(
    bones: &AimBones,
    body: Option<&ResolvedSockets>,
    ik: &mut RiderIkState,
    sockets_q: &Query<&ResolvedSockets>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Support {
    let horn = ik
        .saddle_entity
        .and_then(|saddle| sockets_q.get(saddle).ok())
        .and_then(|sockets| sockets.entities.get("saddle_horn").copied())
        .and_then(|horn| compose_to_world(horn, parents, transforms));
    let (Some(horn), Some(chest)) = (horn, compose_to_world(bones.spine_03, parents, transforms))
    else {
        return Support::default();
    };
    // The authored grip is inside the palm, distal to the hand bone origin at the wrist.
    let palm = body
        .and_then(|sockets| sockets.entities.get("grip_left").copied())
        .unwrap_or(bones.hand_l);
    let target = horn.translation();
    let reached = apply_two_bone_chain(
        bones.upperarm_l,
        bones.forearm_l,
        palm,
        target,
        chest.rotation() * Vec3::new(0.62, -0.58, -0.45),
        ik.offhand_weight,
        bones.upperarm_len,
        bones.forearm_len,
        None,
        parents,
        transforms,
    );
    Support {
        chains: u16::from(reached),
        goal: Some(target),
        reached: compose_to_world(palm, parents, transforms).map(|g| g.translation()),
        pose: Some((
            Side::Left,
            crate::game::presentation::hands::HANDS
                .pose("SaddleGrip")
                .unwrap_or_default(),
        )),
    }
}
