//! Support hand on the weapon (ART-015 V2) and the relaxed hand on the saddle horn (`MOTION06`,
//! `MOTION12`).
//!
//! The support hand follows its profile's keys as full palm frames (position and orientation in
//! the frame of what it touches), rides a moving part when a key says so, and reports its contact
//! phase: its fingers close on a grip only once the palm has really arrived there, so a hand
//! never holds the air.

use bevy::prelude::*;

use super::{
    OffhandTarget, RiderIkState,
    arm::{Arm, Grip, Recall},
    math::{apply_two_bone_chain, compose_to_world},
    weapon_pose::{arm, body_palm, other, weapon_palm, weapon_socket},
};
use crate::assets::{AimBones, ResolvedSockets};
use crate::game::presentation::{
    hands::{HANDS, HandPose},
    profile::{HandKey, PalmFrame, Profile, Side, Timeline},
    timeline::{hand_keys, joint_travel, smooth, timeline},
};

/// Which hand a track of keys drives (ART-015 V2): the support hand always has keys of its own;
/// the carrying hand only when a choreography takes it off its grip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Primary,
    Support,
}

impl Role {
    fn track(self, timeline: &Timeline) -> &[HandKey] {
        match self {
            Self::Primary => &timeline.primary,
            Self::Support => &timeline.support,
        }
    }

    /// The weapon socket key of this hand's resting grip.
    fn home(self) -> &'static str {
        match self {
            Self::Primary => "hand_primary",
            Self::Support => "hand_support",
        }
    }

    fn palm(self, profile: &Profile) -> PalmFrame {
        match self {
            Self::Primary => profile.palm_primary,
            Self::Support => profile.palm_support,
        }
    }

    fn pose(self, profile: &Profile) -> HandPose {
        match self {
            Self::Primary => profile.grip_primary,
            Self::Support => profile.grip_support,
        }
    }
}

/// Where a hand is in its work with the weapon (ART-015 V2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::game) enum ContactPhase {
    #[default]
    Free,
    Approaching,
    Contacting,
    Gripping,
    Supporting,
    Releasing,
    Returning,
}

impl ContactPhase {
    pub(in crate::game) fn name(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Approaching => "approaching",
            Self::Contacting => "contacting",
            Self::Gripping => "gripping",
            Self::Supporting => "supporting",
            Self::Releasing => "releasing",
            Self::Returning => "returning",
        }
    }

    /// The phase between two keys `s` of the way from `from` to `to`, given the palm's miss.
    fn between(from: bool, to: bool, s: f32, miss: f32) -> Self {
        match (from, to) {
            (true, true) if miss < CONTACT_MISS => Self::Supporting,
            (true, true) => Self::Approaching,
            (false, true) if s > 0.8 => Self::Contacting,
            (false, true) => Self::Approaching,
            (true, false) if s < 0.2 => Self::Releasing,
            (true, false) => Self::Returning,
            (false, false) => Self::Free,
        }
    }
}

/// A hand moving between two places with a hold on the weapon at either end rides an arc out
/// from the weapon's bore between them, instead of the straight chord through the stock or the
/// barrel (ART-015 V2, continuous trajectories): this share of the distance, at most `LIFT_MAX`
/// (meters), at the middle of the move.
const LIFT_SHARE: f32 = 0.15;
const LIFT_MAX: f32 = 0.03;

/// How far off the surface the palm moving from `a` (key `from`) to `b` (key `to`) rides at `s`:
/// none for a hand that slides on its hold (a drawn string stays in the fingers).
fn transfer_lift(from: &HandKey, to: &HandKey, a: Vec3, b: Vec3, s: f32) -> f32 {
    let holds = |key: &HandKey| key.contact && !key.at.starts_with("body.");
    if to.slide || !(holds(from) || holds(to)) {
        return 0.0;
    }
    (a.distance(b) * LIFT_SHARE).min(LIFT_MAX) * 4.0 * s * (1.0 - s)
}

/// The direction straight out from the weapon's bore line (its asset +Z axis through the grip)
/// at `point`: off the surface for any hold around a stock, a barrel or a riser, where the palm's
/// own normal may face anywhere half-way through a turn.
fn away_from_bore(weapon: &GlobalTransform, point: Vec3) -> Vec3 {
    let local = weapon.affine().inverse().transform_point3(point);
    let radial = Vec3::new(local.x, local.y, 0.0).normalize_or_zero();
    weapon.rotation() * radial
}

/// A palm this close to its contact counts as on it (meters).
pub(in crate::game) const CONTACT_MISS: f32 = 0.02;
/// Between these misses a contact grip opens toward a relaxed hand (meters).
const OPEN_FROM: f32 = 0.015;
const OPEN_AT: f32 = 0.045;

/// What the support solve did: active chains, the palm it aimed for, its hand pose and phase.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Support {
    pub chains: u16,
    pub goal: Option<Vec3>,
    pub reached: Option<Vec3>,
    pub pose: Option<(Side, HandPose)>,
    pub phase: ContactPhase,
    /// Distance between the palm reached and the contact asked for (meters).
    pub miss: f32,
    /// Share of contact the keys ask for at this moment (0 in the air, 1 holding).
    pub contact: f32,
    /// What the support arm reached, when it solved.
    pub arm: Option<super::arm::Reached>,
}

/// One hand target: the palm frame (a `None` rotation keeps the arm's own hand), the hand pose,
/// and how much of a contact it is.
pub(super) struct Goal {
    pub at: Vec3,
    pub rotation: Option<Quat>,
    /// Share of the way the hand is on its resting grip (1 holding it, where it may turn round
    /// it; 0 away from it).
    pub on_grip: f32,
    pub pose: HandPose,
    pub contact: f32,
    from_contact: bool,
    to_contact: bool,
    s: f32,
    /// How far the palm rides off the surface between two places (`transfer_lift`): it counts
    /// as a miss, so the hand lets go on the way and closes again where it arrives.
    lift: f32,
}

impl Goal {
    pub(super) fn phase(&self, miss: f32) -> ContactPhase {
        ContactPhase::between(self.from_contact, self.to_contact, self.s, miss + self.lift)
    }

    /// The hand pose once the palm's miss is known: a contact whose palm has not arrived opens
    /// toward a relaxed hand instead of closing on the air.
    pub(super) fn fingers(&self, miss: f32) -> HandPose {
        let miss = miss + self.lift;
        let open = self.contact * smooth((miss - OPEN_FROM) / (OPEN_AT - OPEN_FROM));
        let relaxed = HANDS.pose("RelaxedHand").unwrap_or_default();
        self.pose.lerp(&relaxed, open)
    }
}

/// The things a hand key may refer to this frame.
pub(super) struct Frame<'a> {
    pub weapon: Entity,
    pub weapon_world: GlobalTransform,
    pub weapon_sockets: Option<&'a ResolvedSockets>,
    pub body: &'a ResolvedSockets,
    /// The hand's resting palm on the weapon (asset frame).
    pub resting: Transform,
    pub travel: &'a dyn Fn(usize) -> Vec3,
}

/// A key on the hand's resting grip that leaves the palm frame to it.
fn on_grip(key: &HandKey, role: Role) -> bool {
    key.rotation.is_none() && key.at == role.home()
}

/// The keys of `role`'s hand around this moment of `stroke`, if it has any.
fn keyed(
    profile: &Profile,
    stroke: Option<super::WeaponStroke>,
    role: Role,
) -> Option<(&HandKey, &HandKey, f32)> {
    let (timeline, t) = stroke.and_then(|stroke| timeline(profile, stroke))?;
    hand_keys(role.track(timeline), t)
}

/// Share of the way the carrying hand holds its grip at this moment (1 when it has no keys).
pub(super) fn primary_hold(profile: &Profile, stroke: Option<super::WeaponStroke>) -> f32 {
    keyed(profile, stroke, Role::Primary).map_or(1.0, |(from, to, s)| {
        let held = |key| {
            if on_grip(key, Role::Primary) {
                1.0
            } else {
                0.0
            }
        };
        held(from) + (held(to) - held(from)) * s
    })
}

/// A key's palm frame in world space: its reference (a weapon socket riding a joint's travel, or
/// `body.<socket>`), plus its offset, in that reference's frame.
fn place(
    key: &HandKey,
    role: Role,
    frame: &Frame,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> (Vec3, Option<Quat>) {
    if let Some(name) = key.at.strip_prefix("body.") {
        let socket = frame
            .body
            .entities
            .get(name)
            .and_then(|e| compose_to_world(*e, parents, transforms));
        if let Some(socket) = socket {
            let (_, rotation, at) = socket.to_scale_rotation_translation();
            return (
                at + rotation * key.offset,
                key.rotation.map(|r| (rotation * r).normalize()),
            );
        }
    }
    let local = weapon_point(key, role, frame, parents, transforms);
    let rotation = frame.weapon_world.rotation();
    (
        frame.weapon_world.transform_point(local),
        Some((rotation * key.rotation.unwrap_or(frame.resting.rotation)).normalize()),
    )
}

/// A key's palm point in the weapon's asset frame: its socket riding the joint the key follows,
/// plus its offset. The hand's own grip is its profile palm; another socket is the file's.
fn weapon_point(
    key: &HandKey,
    role: Role,
    frame: &Frame,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Vec3 {
    let travel = key.follow.map_or(Vec3::ZERO, |joint| (frame.travel)(joint));
    let local = (key.at != role.home())
        .then(|| {
            weapon_socket(
                frame.weapon,
                frame.weapon_sockets,
                &key.at,
                parents,
                transforms,
            )
        })
        .flatten()
        .map(|t| t.translation)
        // The primary palm is the weapon's origin when the file has no palm socket.
        .or_else(|| (key.at == "hand_primary" && role != Role::Primary).then_some(Vec3::ZERO))
        // A socket the weapon does not export keeps the hand at its resting grip.
        .unwrap_or(frame.resting.translation);
    local + travel + key.offset
}

/// Where `role`'s hand holds the weapon at this moment of `stroke` (asset frame) and how much
/// it holds there: 1 on a contact key on the weapon, 0 once its keys leave for the body or the
/// air. The weapon is kept within that arm's reach only as much as the hand holds it.
pub(super) fn weapon_hold(
    profile: &Profile,
    stroke: Option<super::WeaponStroke>,
    role: Role,
    frame: &Frame,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> (Vec3, f32) {
    let Some((from, to, s)) = keyed(profile, stroke, role) else {
        let travel = role
            .palm(profile)
            .follow
            .map_or(Vec3::ZERO, |joint| (frame.travel)(joint));
        return (frame.resting.translation + travel, 1.0);
    };
    let held = |key: &HandKey| {
        (key.contact && !key.at.starts_with("body."))
            .then(|| weapon_point(key, role, frame, parents, transforms))
    };
    match (held(from), held(to)) {
        (Some(a), Some(b)) => (a.lerp(b, s), 1.0),
        (Some(a), None) => (a, 1.0 - s),
        (None, Some(b)) => (b, s),
        (None, None) => (frame.resting.translation, 0.0),
    }
}

/// Where `role`'s hand goes at this moment of `stroke`: its keys, else its resting grip.
pub(super) fn goal(
    profile: &Profile,
    stroke: Option<super::WeaponStroke>,
    role: Role,
    frame: &Frame,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Goal {
    let Some((from, to, s)) = keyed(profile, stroke, role) else {
        let travel = role
            .palm(profile)
            .follow
            .map_or(Vec3::ZERO, |joint| (frame.travel)(joint));
        return Goal {
            at: frame
                .weapon_world
                .transform_point(frame.resting.translation + travel),
            rotation: Some((frame.weapon_world.rotation() * frame.resting.rotation).normalize()),
            on_grip: 1.0,
            pose: role.pose(profile),
            contact: 1.0,
            from_contact: true,
            to_contact: true,
            s: 0.0,
            lift: 0.0,
        };
    };
    let (a, ra) = place(from, role, frame, parents, transforms);
    let (b, rb) = place(to, role, frame, parents, transforms);
    let rotation = match (ra, rb) {
        (Some(ra), Some(rb)) => Some(ra.slerp(rb, s)),
        (Some(r), None) | (None, Some(r)) => Some(r),
        (None, None) => None,
    };
    let chord = a.lerp(b, s);
    let lift = transfer_lift(from, to, a, b, s);
    let as_weight = |c: bool| if c { 1.0 } else { 0.0 };
    Goal {
        at: chord + away_from_bore(&frame.weapon_world, chord) * lift,
        rotation,
        on_grip: if on_grip(from, role) && on_grip(to, role) {
            1.0
        } else {
            0.0
        },
        pose: from.pose.lerp(&to.pose, s),
        contact: as_weight(from.contact) + (as_weight(to.contact) - as_weight(from.contact)) * s,
        from_contact: from.contact,
        to_contact: to.contact,
        s,
        lift,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn solve_offhand(
    bones: &AimBones,
    body: Option<&ResolvedSockets>,
    ik: &mut RiderIkState,
    profile: &Profile,
    weapon_world: Option<GlobalTransform>,
    step: f32,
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
            let side = other(profile.primary);
            let arm = arm(bones, side);
            let stroke = ik.stroke.filter(|_| !ik.stowed);
            let travel = |joint| joint_travel(profile, stroke, joint);
            let frame = Frame {
                weapon,
                weapon_world,
                weapon_sockets,
                body,
                resting: weapon_palm(
                    weapon,
                    weapon_sockets,
                    "hand_support",
                    profile.palm_support,
                    parents,
                    transforms,
                ),
                travel: &travel,
            };
            let goal = goal(profile, stroke, Role::Support, &frame, parents, transforms);
            let pole = weapon_world.rotation() * profile.support_elbow;
            let grip = profile.palm_support.grip.filter(|_| goal.on_grip >= 1.0);
            let grip = goal.rotation.zip(grip).map(|(rotation, grip)| Grip {
                center: goal.at + rotation * Vec3::Y * grip.radius,
                axis: (weapon_world.rotation() * grip.axis).normalize(),
                roll: grip.roll,
            });
            let reached = place_hand(
                &arm,
                body,
                &goal,
                grip.as_ref(),
                pole,
                ik.offhand_weight,
                Some(Recall {
                    memory: &mut ik.support_arm,
                    step,
                }),
                parents,
                transforms,
            );
            // Measured against the palm frame asked for after turning round the grip.
            let miss = reached.map_or(f32::MAX, |r| {
                r.palm.translation().distance(r.target.translation)
            });
            let arm_reached = reached;
            let (reached, aimed) = (
                reached.map(|r| r.palm.translation()),
                reached.map_or(goal.at, |r| r.target.translation),
            );
            Support {
                chains: u16::from(reached.is_some()),
                goal: Some(aimed),
                reached,
                pose: Some((side, goal.fingers(miss))),
                phase: goal.phase(miss),
                miss,
                contact: goal.contact,
                arm: arm_reached,
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn place_hand(
    arm: &Arm,
    body: &ResolvedSockets,
    goal: &Goal,
    grip: Option<&Grip>,
    pole: Vec3,
    weight: f32,
    recall: Option<Recall>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<super::arm::Reached> {
    let local = body_palm(body, arm, parents, transforms);
    // A key without a palm frame keeps the hand the arm brings.
    let rotation = goal.rotation.or_else(|| {
        let hand = compose_to_world(arm.hand, parents, transforms)?.rotation();
        Some(hand * local.map_or(Quat::IDENTITY, |l| l.rotation))
    })?;
    let palm = Transform::from_translation(goal.at).with_rotation(rotation);
    super::arm::reach_palm(
        arm, local, palm, grip, pole, weight, recall, parents, transforms,
    )
}

/// The left elbow's bend direction while its palm rests on the saddle horn, in the chest
/// (`spine_03`) frame.
pub(in crate::game) const SADDLE_ELBOW_POLE: Vec3 = Vec3::new(0.62, -0.58, -0.45);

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
        chest.rotation() * SADDLE_ELBOW_POLE,
        ik.offhand_weight,
        bones.upperarm_len,
        bones.forearm_len,
        None,
        parents,
        transforms,
    );
    let at = compose_to_world(palm, parents, transforms).map(|g| g.translation());
    Support {
        chains: u16::from(reached),
        goal: Some(target),
        reached: at,
        pose: Some((Side::Left, HANDS.pose("SaddleGrip").unwrap_or_default())),
        phase: ContactPhase::Gripping,
        miss: at.map_or(0.0, |a| a.distance(target)),
        contact: 1.0,
        arm: None,
    }
}

#[cfg(test)]
mod tests {
    use super::ContactPhase;

    #[test]
    fn a_hand_moving_between_two_holds_rides_off_the_surface_and_lands_on_each() {
        let key = |at: &str, contact: bool| super::HandKey {
            t: 0.0,
            at: at.to_owned(),
            offset: bevy::prelude::Vec3::ZERO,
            pose: Default::default(),
            rotation: None,
            contact,
            follow: None,
            slide: false,
        };
        let (forend, muzzle) = (key("hand_support", true), key("reload_muzzle", true));
        let (a, b) = (bevy::prelude::Vec3::ZERO, bevy::prelude::Vec3::Z * 0.6);
        // Lands exactly on both holds and is highest, at most LIFT_MAX, half-way.
        assert_eq!(super::transfer_lift(&forend, &muzzle, a, b, 0.0), 0.0);
        assert_eq!(super::transfer_lift(&forend, &muzzle, a, b, 1.0), 0.0);
        let middle = super::transfer_lift(&forend, &muzzle, a, b, 0.5);
        assert!((middle - super::LIFT_MAX).abs() < 1e-6);
        assert!(super::transfer_lift(&forend, &muzzle, a, b, 0.25) < middle);
        // A hand travelling between body sockets keeps its own path.
        let (hip, back) = (key("body.hip", false), key("body.back", false));
        assert_eq!(super::transfer_lift(&hip, &back, a, b, 0.5), 0.0);
        // A hand drawing a string back to its latch keeps it in the fingers all the way.
        let latch = super::HandKey {
            slide: true,
            ..key("reload_latch", true)
        };
        assert_eq!(super::transfer_lift(&muzzle, &latch, a, b, 0.5), 0.0);
        // The arc rises straight out from the bore: under the barrel it goes further under.
        let weapon = bevy::prelude::GlobalTransform::from_translation(bevy::prelude::Vec3::X);
        let under = bevy::prelude::Vec3::new(1.0, -0.05, 0.3);
        let away = super::away_from_bore(&weapon, under);
        assert!(away.abs_diff_eq(bevy::prelude::Vec3::NEG_Y, 1e-5), "{away}");
    }

    #[test]
    fn a_hand_supports_only_where_both_keys_hold_and_the_palm_arrived() {
        assert_eq!(
            ContactPhase::between(true, true, 0.5, 0.005),
            ContactPhase::Supporting
        );
        assert_eq!(
            ContactPhase::between(true, true, 0.5, 0.08),
            ContactPhase::Approaching
        );
        assert_eq!(
            ContactPhase::between(false, true, 0.9, 0.0),
            ContactPhase::Contacting
        );
        assert_eq!(
            ContactPhase::between(true, false, 0.1, 0.0),
            ContactPhase::Releasing
        );
        assert_eq!(
            ContactPhase::between(true, false, 0.6, 0.0),
            ContactPhase::Returning
        );
        assert_eq!(
            ContactPhase::between(false, false, 0.6, 0.0),
            ContactPhase::Free
        );
    }
}
