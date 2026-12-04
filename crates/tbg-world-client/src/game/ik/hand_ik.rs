//! Support hand on the weapon (ART-015 V2) and the relaxed hand on the saddle horn (`MOTION06`,
//! `MOTION12`).
//!
//! The support hand follows its profile's keys as full palm frames (position and orientation in
//! the frame of what it touches), rides a moving part when a key says so, and reports its contact
//! phase: its fingers close on a grip only once the palm has really arrived there, so a hand
//! never holds the air. Both of its holds go through the same anatomical arm solver and arm
//! memory, and the palm travels from one to the other instead of jumping.

use bevy::prelude::*;

use super::{
    OffhandTarget, RiderIkState,
    arm::{Arm, Grip, Reached, Recall, reach_palm},
    arm_clearance::{ArmGuard, Surroundings},
    math::compose_to_world,
    weapon_pose::{arm, body_palm, chest_frame, other, weapon_palm, weapon_socket},
};
use crate::assets::{AimBones, ResolvedSockets};
use crate::game::presentation::{
    hands::{HANDS, HandPose},
    profile::{HandKey, PalmFrame, Profile, Side, Timeline, palm_rotation},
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

/// How long the support palm takes to travel between the weapon and the saddle horn (seconds):
/// sized so long bow returns (~0.9 m including spine untwist) peak smoothly under 4 m/s.
pub(super) const HANDOVER_S: f32 = 0.45;

/// The handover's path bows forward and outward to the arm's own side by this share of its length,
/// at most `HANDOVER_ARC_MAX` (meters), at the middle of the way: the straight line from a bow's
/// string anchor at the face to the saddle horn runs along the chest, and the hand would pass
/// through the chest or belly.
const HANDOVER_ARC: f32 = 0.26;
const HANDOVER_ARC_MAX: f32 = 0.15;

/// The support palm's handover between its holds (rider rest fix): where the palm last arrived,
/// with the pole its elbow bent toward, and where it left from when its hold changed, and how
/// long ago that was. The pole travels with the palm: the arm's remembered swivel is about the
/// pole, so a pole that jumped would swing the elbow through the trunk.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct Handover {
    hold: Option<(OffhandTarget, Side)>,
    last: Option<Held>,
    from: Option<Held>,
    elapsed: f32,
}

/// A palm the support hand reached and its elbow pole, in the chest's frame so a moving mount
/// carries them. Not in a weapon's frame: a hand that left a gun's forend riding the gun down onto
/// the lap would drag its forearm through the belly (measured).
#[derive(Clone, Copy, Debug)]
struct Held {
    palm: Transform,
    pole: Vec3,
}

impl Handover {
    pub(super) fn tick(&mut self, dt: f32) {
        self.elapsed += dt;
    }

    /// A new hold for the same hand starts a handover from the palm last reached; another hand
    /// starts from its own clip pose, faded in by its weight.
    fn begin(&mut self, target: OffhandTarget, side: Side) {
        if self.hold == Some((target, side)) {
            return;
        }
        if self.hold.map(|(_, hand)| hand) != Some(side) {
            self.last = None;
        }
        self.hold = Some((target, side));
        self.from = self.last;
        self.elapsed = 0.0;
    }

    /// The hand a hold last put the palm in, while its palm is remembered to fade out from.
    fn released_side(&self) -> Option<Side> {
        self.last.and(self.hold.map(|(_, side)| side))
    }

    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    /// The palm and the elbow pole to aim for on the way to `goal` and `pole` (world), and how
    /// far along the way they are (1 there); `anchor` is the pelvis frame (immune to spine stance
    /// twist), `forward` and `outward` point ahead and out to the arm's side.
    fn along(
        &self,
        anchor: &GlobalTransform,
        forward: Vec3,
        outward: Vec3,
        goal: Transform,
        pole: Vec3,
    ) -> (Transform, Vec3, f32) {
        let Some(held) = self.from.filter(|_| self.elapsed < HANDOVER_S) else {
            return (goal, pole, 1.0);
        };
        let from = anchor.mul_transform(held.palm).compute_transform();
        let pole = pole.normalize_or(Vec3::NEG_Y);
        let from_pole = (anchor.rotation() * held.pole).normalize_or(pole);
        let s = smooth(self.elapsed / HANDOVER_S);
        let arc =
            (from.translation.distance(goal.translation) * HANDOVER_ARC).min(HANDOVER_ARC_MAX);
        let mid = 4.0 * s * (1.0 - s);
        let bow_dir = (forward * 0.65 + outward * 0.85).normalize_or(forward);
        let out = bow_dir * (arc * mid);
        let palm = Transform::from_translation(from.translation.lerp(goal.translation, s) + out)
            .with_rotation(from.rotation.slerp(goal.rotation, s).normalize());
        let turn = Quat::IDENTITY.slerp(Quat::from_rotation_arc(from_pole, pole), s);
        let mid_pole = ((turn * from_pole) + outward * (0.45 * mid)).normalize_or(pole);
        (palm, mid_pole, s)
    }

    fn arrived(&mut self, anchor: &GlobalTransform, reached: Option<(&Reached, Vec3)>) {
        self.last = reached.map(|(r, pole)| Held {
            palm: r.palm.reparented_to(anchor),
            pole: (anchor.rotation().inverse() * pole).normalize_or_zero(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn solve_offhand(
    bones: &AimBones,
    body: Option<&ResolvedSockets>,
    around: &Surroundings,
    ik: &mut RiderIkState,
    profile: &Profile,
    weapon_world: Option<GlobalTransform>,
    step: f32,
    sockets_q: &Query<&ResolvedSockets>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Support {
    let side = match ik.offhand_target {
        _ if ik.offhand_weight <= 0.02 => None,
        OffhandTarget::None => ik.handover.released_side(),
        OffhandTarget::WeaponForend => Some(other(profile.primary)),
        OffhandTarget::SaddleHorn => Some(rest_side(ik, profile)),
    };
    let anchor = compose_to_world(bones.pelvis, parents, transforms)
        .or_else(|| compose_to_world(bones.spine_03, parents, transforms));
    let (Some(side), Some(body), Some(anchor)) = (side, body, anchor) else {
        ik.handover.forget();
        return Support::default();
    };
    let releasing = ik.offhand_target == OffhandTarget::None;
    if !releasing {
        ik.handover.begin(ik.offhand_target, side);
    }
    let frame = chest_frame(bones, parents, transforms);
    let forward = frame.map_or(Vec3::ZERO, |c| c * Vec3::Z);
    let mirror = match side {
        Side::Left => 1.0,
        Side::Right => -1.0,
    };
    let outward = frame.map_or(Vec3::ZERO, |c| c * (Vec3::X * mirror));
    // Measured after the carrying arm moved: the support arm keeps out of it as it is now.
    let guard = ArmGuard::around(bones, around, side, parents, transforms);
    let at = Reach {
        arm: arm(bones, side),
        body,
        anchor,
        frame,
        forward,
        outward,
        step,
        guard: guard.as_ref(),
    };
    if releasing {
        return release(&at, ik, parents, transforms);
    }
    let support = match ik.offhand_target {
        OffhandTarget::SaddleHorn => saddle_horn(bones, &at, ik, sockets_q, parents, transforms),
        _ => forend(
            &at,
            ik,
            profile,
            weapon_world,
            sockets_q,
            parents,
            transforms,
        ),
    };
    ik.handover.arrived(
        &at.anchor,
        support
            .as_ref()
            .and_then(|s| s.support.arm.as_ref().map(|arm| (arm, s.pole))),
    );
    let elbow = compose_to_world(at.arm.lower, parents, transforms).map(|g| g.translation());
    ik.debug_support_pole = elbow.zip(support.as_ref().map(|s| s.pole));
    support.map_or_else(Support::default, |s| s.support)
}

/// The support hand after its hold ended (a stroke over, the horn let go): the palm it last held,
/// carried in the pelvis frame, fades back to the clip's own palm with the weight. Dropping the
/// solve at once would pop the hand to the clip in one frame (measured: 0.75 m in 15 ms).
fn release(
    at: &Reach,
    ik: &mut RiderIkState,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Support {
    let Some(held) = ik.handover.last else {
        return Support::default();
    };
    let local = body_palm(at.body, &at.arm, parents, transforms);
    let mut palm = at.anchor.mul_transform(held.palm).compute_transform();
    let k = ik.offhand_weight.clamp(0.0, 1.0);
    let mid = 4.0 * k * (1.0 - k);
    palm.translation += (at.forward * 0.05 + at.outward * 0.07) * mid;
    let base_pole = at.anchor.rotation() * held.pole;
    let pole = (base_pole + at.outward * (0.45 * mid)).normalize_or(base_pole);
    let reached = reach_palm(
        &at.arm,
        local,
        palm,
        None,
        pole,
        ik.offhand_weight,
        Some(Recall {
            memory: &mut ik.support_arm,
            step: at.step,
            guard: at.guard,
        }),
        parents,
        transforms,
    );
    Support {
        chains: u16::from(reached.is_some()),
        arm: reached,
        ..Support::default()
    }
}

/// The arm one support solve moves and what it reaches with.
struct Reach<'a> {
    arm: Arm,
    body: &'a ResolvedSockets,
    anchor: GlobalTransform,
    /// The chest's frame (`chest_frame`), when the spine and shoulders resolve.
    frame: Option<Quat>,
    /// The way the chest faces (`chest_frame`'s +Z).
    forward: Vec3,
    /// Outward to `arm.side` in the chest's frame (`chest_frame`'s +/-X).
    outward: Vec3,
    /// How far the arm's choice may move this frame (radians).
    step: f32,
    /// The volumes the arm keeps out of.
    guard: Option<&'a ArmGuard>,
}

/// One support solve: what it did, and the elbow pole it bent toward.
struct Solved {
    support: Support,
    pole: Vec3,
}

/// Puts the support palm on `palm` (world), its elbow bent toward `pole`, by way of the handover;
/// with `grip`, once arrived, the hand may turn round it. Returns what the arm reached, how far
/// along the handover it is and the pole it bent toward.
#[allow(clippy::too_many_arguments)]
fn reach_support(
    at: &Reach,
    ik: &mut RiderIkState,
    palm: Transform,
    grip: Option<&Grip>,
    pole: Vec3,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> (Option<Reached>, f32, Vec3) {
    let local = body_palm(at.body, &at.arm, parents, transforms);
    let (palm, pole, s) = ik
        .handover
        .along(&at.anchor, at.forward, at.outward, palm, pole);
    let reached = reach_palm(
        &at.arm,
        local,
        palm,
        grip.filter(|_| s >= 1.0),
        pole,
        ik.offhand_weight,
        Some(Recall {
            memory: &mut ik.support_arm,
            step: at.step,
            guard: at.guard,
        }),
        parents,
        transforms,
    );
    (reached, s, pole)
}

/// The support hand on the weapon: its profile's keys, else its resting grip on the forend.
#[allow(clippy::too_many_arguments)]
fn forend(
    at: &Reach,
    ik: &mut RiderIkState,
    profile: &Profile,
    weapon_world: Option<GlobalTransform>,
    sockets_q: &Query<&ResolvedSockets>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Solved> {
    let weapon = ik.weapon_entity?;
    let weapon_world = weapon_world.or_else(|| compose_to_world(weapon, parents, transforms))?;
    let weapon_sockets = sockets_q.get(weapon).ok();
    let stroke = ik.stroke.filter(|_| !ik.stowed);
    let travel = |joint| joint_travel(profile, stroke, joint);
    let frame = Frame {
        weapon,
        weapon_world,
        weapon_sockets,
        body: at.body,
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
    let aim_pole = weapon_world.rotation() * profile.support_elbow;
    // Blend from the rest elbow pole as pose_weight leaves 0, whether stroke is live or fading
    // out, so entering Aim/Release never snaps the support elbow inward while the weapon still sits across the chest.
    let rest_pole = profile
        .rest
        .mode(ik.seated())
        .and_then(|mode| mode.support_elbow)
        .zip(at.frame)
        .map(|(elbow, chest)| chest * elbow);
    let pole = rest_pole.map_or(aim_pole, |rest| {
        let to_rest = (1.0 - ik.pose_weight()).clamp(0.0, 1.0).sqrt();
        aim_pole.lerp(rest, to_rest).normalize_or(aim_pole)
    });
    let grip = profile.palm_support.grip.filter(|_| goal.on_grip >= 1.0);
    let grip = goal.rotation.zip(grip).map(|(rotation, grip)| Grip {
        center: goal.at + rotation * Vec3::Y * grip.radius,
        axis: (weapon_world.rotation() * grip.axis).normalize(),
        roll: grip.roll,
    });
    let local = body_palm(at.body, &at.arm, parents, transforms);
    let palm = palm_goal(&at.arm, local, goal.at, goal.rotation, parents, transforms)?;
    let (reached, s, pole) = reach_support(at, ik, palm, grip.as_ref(), pole, parents, transforms);
    // Measured against the palm frame asked for after turning round the grip; on the way there,
    // against the hold itself, so the fingers close only where the palm arrives.
    let miss = reached.map_or(f32::MAX, |r| {
        let asked = if s >= 1.0 {
            r.target.translation
        } else {
            goal.at
        };
        r.palm.translation().distance(asked)
    });
    let aimed = reached
        .filter(|_| s >= 1.0)
        .map_or(goal.at, |r| r.target.translation);
    Some(Solved {
        support: Support {
            chains: u16::from(reached.is_some()),
            goal: Some(aimed),
            reached: reached.map(|r| r.palm.translation()),
            pose: Some((at.arm.side, goal.fingers(miss))),
            phase: goal.phase(miss),
            miss,
            contact: goal.contact,
            arm: reached,
        },
        pole,
    })
}

/// The palm frame a goal asks for: one without a rotation keeps the hand the arm brings.
fn palm_goal(
    arm: &Arm,
    local: Option<Transform>,
    at: Vec3,
    rotation: Option<Quat>,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Transform> {
    let rotation = rotation.or_else(|| {
        let hand = compose_to_world(arm.hand, parents, transforms)?.rotation();
        Some(hand * local.map_or(Quat::IDENTITY, |l| l.rotation))
    })?;
    Some(Transform::from_translation(at).with_rotation(rotation))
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
) -> Option<Reached> {
    let local = body_palm(body, arm, parents, transforms);
    let palm = palm_goal(arm, local, goal.at, goal.rotation, parents, transforms)?;
    reach_palm(
        arm, local, palm, grip, pole, weight, recall, parents, transforms,
    )
}

/// The elbow's bend while its palm rests on the saddle horn when the riding clip gives none of
/// its own: out to the side, down and back, in the chest's frame (`chest_frame`: +X the body's
/// left, +Y up its spine, +Z forward) for the left arm, mirrored for the right.
const SADDLE_ELBOW_POLE: Vec3 = Vec3::new(0.72, -0.52, -0.45);

/// The right palm resting on the saddle horn, as (normal, fingers) in the chest frame
/// (`chest_frame`): the riding clip's own left palm there (toward the belly, the fingers curled
/// over the horn), measured on `human_base` and `relic_scout` and mirrored. The right hand takes
/// the horn only beside a bow, and its clip holds it on the thigh, turned for the thigh.
const HORN_PALM_RIGHT: (Vec3, Vec3) = (Vec3::new(0.41, 0.09, -0.91), Vec3::new(0.84, -0.43, 0.33));

/// How far off its shoulder-to-wrist line the clip must hold the elbow for its bend to count
/// (meters).
const CLIP_BEND_MIN: f32 = 0.02;

/// The hand that rests on the horn: the one not carrying a weapon (the right hand beside a bow),
/// the left with none.
pub(super) fn rest_side(ik: &RiderIkState, profile: &Profile) -> Side {
    if ik.weapon_entity.is_some() && !ik.stowed {
        other(profile.primary)
    } else {
        Side::Left
    }
}

/// The bend a resting elbow keeps: the riding clip's own, off its shoulder-to-wrist line, so the
/// arm keeps the animator's elbow; `SADDLE_ELBOW_POLE` where the clip holds the arm nearly
/// straight or bends the elbow toward the body's midline, which no shoulder can do without the
/// arm passing through the trunk.
pub(super) fn rest_elbow_pole(
    bones: &AimBones,
    arm: &Arm,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Vec3> {
    let chest = chest_frame(bones, parents, transforms)?;
    let at = |e| compose_to_world(e, parents, transforms).map(|g| g.translation());
    Some(rest_bend(
        chest,
        arm.side,
        [at(arm.upper)?, at(arm.lower)?, at(arm.hand)?],
    ))
}

/// `rest_elbow_pole` from the chest frame and the shoulder, elbow and wrist points.
fn rest_bend(chest: Quat, side: Side, [shoulder, elbow, wrist]: [Vec3; 3]) -> Vec3 {
    let mirror = match side {
        Side::Left => 1.0,
        Side::Right => -1.0,
    };
    let outward = chest * (Vec3::X * mirror);
    let axis = (wrist - shoulder).normalize_or_zero();
    let off = elbow - shoulder;
    let bend = off - axis * off.dot(axis);
    if bend.length() < CLIP_BEND_MIN || bend.dot(outward) <= 0.0 {
        return (chest * (SADDLE_ELBOW_POLE * Vec3::new(mirror, 1.0, 1.0))).normalize();
    }
    let dir = bend.normalize();
    if dir.dot(outward) < 0.72 {
        return (dir + outward * 0.45).normalize();
    }
    dir
}

/// The free hand resting on the saddle horn while riding (`MOTION06`): the anatomical arm solver
/// (elbow hinge, wrist range, arm memory) puts its palm on the horn, the left hand turned as the
/// riding clip turns it (the right as `HORN_PALM_RIGHT`) and the elbow bent where the clip bends
/// it.
fn saddle_horn(
    bones: &AimBones,
    at: &Reach,
    ik: &mut RiderIkState,
    sockets_q: &Query<&ResolvedSockets>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Solved> {
    let horn = ik
        .saddle_entity
        .and_then(|saddle| sockets_q.get(saddle).ok())
        .and_then(|sockets| sockets.entities.get("saddle_horn").copied())
        .and_then(|horn| compose_to_world(horn, parents, transforms))?
        .translation();
    let pole = rest_elbow_pole(bones, &at.arm, parents, transforms)?;
    let pole = (pole + at.outward * 0.45 + at.forward * 0.50).normalize_or(pole);
    let local = body_palm(at.body, &at.arm, parents, transforms);
    let rotation = match at.arm.side {
        Side::Left => None,
        Side::Right => {
            let (normal, fingers) = HORN_PALM_RIGHT;
            Some(chest_frame(bones, parents, transforms)? * palm_rotation(normal, fingers))
        }
    };
    let palm = palm_goal(&at.arm, local, horn, rotation, parents, transforms)?;
    let (reached, s, pole) = reach_support(at, ik, palm, None, pole, parents, transforms);
    let reached = reached?;
    let miss = reached.palm.translation().distance(horn);
    let relaxed = HANDS.pose("RelaxedHand").unwrap_or_default();
    let grip = HANDS.pose("SaddleGrip").unwrap_or_default();
    let open = smooth((miss - OPEN_FROM) / (OPEN_AT - OPEN_FROM));
    Some(Solved {
        support: Support {
            chains: 1,
            goal: Some(horn),
            reached: Some(reached.palm.translation()),
            pose: Some((at.arm.side, grip.lerp(&relaxed, open))),
            phase: if s >= 1.0 {
                ContactPhase::Gripping
            } else {
                ContactPhase::Approaching
            },
            miss,
            contact: 1.0,
            arm: Some(reached),
        },
        pole,
    })
}

#[cfg(test)]
mod tests {
    use super::ContactPhase;
    use bevy::prelude::{GlobalTransform, Quat, Transform, Vec3};

    #[test]
    fn a_resting_elbow_never_bends_toward_the_trunk() {
        // Rider rest diagnosis, cause 1: the saddle-horn elbow pole pointed across the body. The
        // chest faces +Z with its left at +X, turned a little, as a riding clip turns it.
        let chest = Quat::from_rotation_y(0.4);
        let left = chest * Vec3::X;
        let shoulder = |side: f32| chest * Vec3::new(0.18 * side, 1.4, 0.0);
        let wrist = |side: f32| chest * Vec3::new(0.02 * side, 1.0, 0.18);
        for (side, sign) in [(super::Side::Left, 1.0), (super::Side::Right, -1.0)] {
            let (s, w) = (shoulder(sign), wrist(sign));
            // A clip elbow out to the side is kept as it is.
            let out = chest * Vec3::new(0.28 * sign, 1.2, -0.05);
            let kept = super::rest_bend(chest, side, [s, out, w]);
            assert!(kept.dot(left * sign) > 0.5, "{side:?}: {kept}");
            // An elbow the clip holds toward the midline, or not at all, falls back to a pole
            // that points out to that arm's side, down and back.
            for elbow in [chest * Vec3::new(0.0, 1.2, 0.02), s.lerp(w, 0.5)] {
                let pole = super::rest_bend(chest, side, [s, elbow, w]);
                assert!(pole.dot(left * sign) > 0.5, "{side:?}: {pole}");
                assert!(pole.dot(chest * Vec3::NEG_Y) > 0.4, "{side:?}: {pole}");
                assert!(pole.dot(chest * Vec3::NEG_Z) > 0.3, "{side:?}: {pole}");
            }
        }
    }

    #[test]
    fn the_support_palm_travels_between_its_holds_instead_of_jumping() {
        use super::{HANDOVER_S, Handover, OffhandTarget, Side};
        let anchor = GlobalTransform::from_translation(Vec3::new(0.0, 1.0, 0.0));
        let forend = Transform::from_xyz(0.1, 1.9, 0.5);
        let horn = Transform::from_xyz(0.0, 1.6, 0.15);
        let reached = |palm: Transform| super::Reached {
            palm: palm.into(),
            target: palm,
            short: 0.0,
            strain: 0.0,
            wrist: Default::default(),
            contact: None,
            roll: 0.0,
        };
        // The forend's elbow points down under the weapon, the horn's out to the side.
        let (under, out) = (Vec3::NEG_Y, Vec3::X);
        let mut handover = Handover::default();
        handover.begin(OffhandTarget::WeaponForend, Side::Left);
        assert_eq!(
            handover.along(&anchor, Vec3::Z, Vec3::X, forend, under).2,
            1.0
        );
        handover.arrived(&anchor, Some((&reached(forend), under)));
        // The shot ends: the palm leaves from the forend and arrives on the horn.
        handover.begin(OffhandTarget::SaddleHorn, Side::Left);
        let (start, pole, s) = handover.along(&anchor, Vec3::Z, Vec3::X, horn, out);
        assert!(start.translation.distance(forend.translation) < 1e-5 && s == 0.0);
        assert!(pole.distance(under) < 1e-5, "{pole}");
        let dt = 1.0 / 120.0;
        let (mut last, mut last_pole) = (start.translation, pole);
        let (mut fastest, mut swing, mut bow_fwd, mut bow_out): (f32, f32, f32, f32) =
            (0.0, 0.0, 0.0, 0.0);
        while handover.elapsed < HANDOVER_S {
            handover.tick(dt);
            let (palm, pole, s) = handover.along(&anchor, Vec3::Z, Vec3::X, horn, out);
            fastest = fastest.max(palm.translation.distance(last) / dt);
            swing = swing.max(pole.angle_between(last_pole));
            let chord = forend.translation.lerp(horn.translation, s);
            bow_fwd = bow_fwd.max((palm.translation - chord).dot(Vec3::Z));
            bow_out = bow_out.max((palm.translation - chord).dot(Vec3::X));
            (last, last_pole) = (palm.translation, pole);
        }
        assert!(last.distance(horn.translation) < 1e-5, "{last}");
        assert!(last_pole.distance(out) < 1e-5, "{last_pole}");
        // On the way, the palm bows both forward and outward, away from the chest.
        assert!(bow_fwd > 0.04, "{bow_fwd} m in front of the chord");
        assert!(bow_out > 0.05, "{bow_out} m outward from the chord");
        // ART-015 V2: a hand moves at most 4 m/s; its elbow's pole turns, it never jumps.
        assert!(fastest < 4.0, "{fastest} m/s");
        assert!(swing < 0.1, "{swing} rad in one frame");
        // The other hand takes the horn (a bow comes out): it starts from its own pose.
        handover.arrived(&anchor, Some((&reached(horn), out)));
        handover.begin(OffhandTarget::SaddleHorn, Side::Right);
        assert_eq!(
            handover.along(&anchor, Vec3::Z, Vec3::NEG_X, horn, out).2,
            1.0
        );
    }

    #[test]
    fn pelvis_anchored_handover_keeps_right_hand_outward_when_spine_untwists() {
        use super::{HANDOVER_S, Handover, OffhandTarget, Side};
        // Even if the upper spine untwists from -65 deg, an anchor on the pelvis keeps a
        // right-arm handover (bow string -> saddle horn) outward to the right (-X), never +X.
        let pelvis = GlobalTransform::from_translation(Vec3::new(0.0, 1.0, 0.0));
        let string_anchor = Transform::from_xyz(-0.08, 1.55, 0.18);
        let horn = Transform::from_xyz(0.0, 1.15, 0.22);
        let reached = super::Reached {
            palm: string_anchor.into(),
            target: string_anchor,
            short: 0.0,
            strain: 0.0,
            wrist: Default::default(),
            contact: None,
            roll: 0.0,
        };
        let mut handover = Handover::default();
        handover.begin(OffhandTarget::WeaponForend, Side::Right);
        handover.arrived(&pelvis, Some((&reached, Vec3::NEG_X)));
        handover.begin(OffhandTarget::SaddleHorn, Side::Right);
        for _ in 0..8 {
            handover.tick(HANDOVER_S / 16.0);
            let (palm, pole, _) = handover.along(&pelvis, Vec3::Z, Vec3::NEG_X, horn, Vec3::NEG_X);
            assert!(
                palm.translation.x < -0.05,
                "crossed chest: {:?}",
                palm.translation
            );
            assert!(pole.x < -0.5, "pole turned inward: {pole:?}");
        }
    }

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
