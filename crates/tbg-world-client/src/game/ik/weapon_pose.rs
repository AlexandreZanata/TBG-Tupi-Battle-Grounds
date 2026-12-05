//! Weapon placement (ART-015 V2). The weapon hangs from its ready contact (a stock's butt in the
//! shoulder pocket, a drawn string at the face), follows its choreography in the aim basis, is
//! kept out of its holder's body and mount and inside both arms' reach, and is finally carried by
//! the palm the primary arm actually reached, so it never floats out of the hand.
//!
//! The flow is one-way and bounded: weapon → clearance and reach (a few corrective steps) →
//! primary arm → weapon follows that palm. The support hand is solved afterwards against this
//! final weapon and never moves it, so there is no loop between the hands and the weapon. While a
//! choreography takes the carrying hand off its grip (its own keys), the weapon stays where the
//! choreography puts it, inside the support arm's reach, and that hand follows its keys.

use super::arm::{Arm, ArmMemory, Grip, Reached, Recall, reach_palm};
use super::arm_clearance::{ArmGuard, Surroundings};
use super::clearance::push_out;
use super::hand_ik::{self, ContactPhase, Role};
use super::math::compose_to_world;
use super::volumes::{Capsule, Part, VOLUMES, place_body, place_weapon};
use crate::{
    assets::{AimBones, ResolvedSockets},
    game::{
        presentation::hands::HandPose,
        presentation::profile::{PalmFrame, Profile, ReadyFrom, Side},
        presentation::timeline::{joint_travel, turn_rotation, weapon_motion},
        riders::AimTracker,
    },
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) enum WeaponStroke {
    /// Seconds since the aim started.
    Aim(f32),
    Release(f32),
    Reload(f32),
}

pub(super) fn arm(bones: &AimBones, side: Side) -> Arm {
    match side {
        Side::Left => Arm {
            side,
            clavicle: bones.clavicle_l,
            upper: bones.upperarm_l,
            lower: bones.forearm_l,
            hand: bones.hand_l,
            attach: "weapon_left",
            palm: "palm_l",
            wrist_rest: bones.wrist_rest[0],
            poles: bones.arm_poles[0],
            upper_len: bones.upperarm_len,
            lower_len: bones.forearm_len,
        },
        Side::Right => Arm {
            side,
            clavicle: bones.clavicle_r,
            upper: bones.upperarm_r,
            lower: bones.forearm_r,
            hand: bones.hand_r,
            attach: "weapon_right",
            palm: "palm_r",
            wrist_rest: bones.wrist_rest[1],
            poles: bones.arm_poles[1],
            upper_len: bones.upperarm_len,
            lower_len: bones.forearm_len,
        },
    }
}

pub(super) fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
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

/// A palm frame of the weapon in its own asset frame: the profile's point (or the socket it
/// names), else the file's palm socket, always with the profile's orientation (an asset socket's
/// axes were authored for the mesh, not for a wrist that has to reach them).
pub(super) fn weapon_palm(
    weapon: Entity,
    sockets: Option<&ResolvedSockets>,
    key: &str,
    frame: PalmFrame,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Transform {
    let socket = |key| weapon_socket(weapon, sockets, key, parents, transforms);
    let at = frame
        .at
        .or_else(|| {
            frame
                .socket
                .and_then(|key| socket(key).or_else(|| socket("grip_left")))
                .map(|t| t.translation)
        })
        .or_else(|| socket(key).map(|t| t.translation))
        .unwrap_or(Vec3::ZERO);
    Transform::from_translation(at).with_rotation(frame.rotation)
}

/// A palm frame's grip in world space, for the weapon placed at `weapon`.
pub(super) fn grip_world(
    frame: &PalmFrame,
    palm: &Transform,
    weapon: &GlobalTransform,
) -> Option<Grip> {
    let grip = frame.grip?;
    let rotation = weapon.rotation();
    Some(Grip {
        center: weapon.transform_point(palm.translation + palm.rotation * Vec3::Y * grip.radius),
        axis: (rotation * grip.axis).normalize(),
        roll: grip.roll,
    })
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

/// The chest's frame (+X the body's left, +Y up its spine, +Z forward) from its joints, so a
/// pose offset turns with the chest whatever the bones' own axis conventions.
pub(super) fn chest_frame(
    bones: &AimBones,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Quat> {
    let at = |e| compose_to_world(e, parents, transforms).map(|g| g.translation());
    let up = (at(bones.neck)? - at(bones.spine_03)?).normalize_or(Vec3::Y);
    let across = at(bones.upperarm_l)? - at(bones.upperarm_r)?;
    let left = (across - up * across.dot(up)).normalize_or(Vec3::X);
    Some(Quat::from_mat3(&Mat3::from_cols(left, up, left.cross(up))).normalize())
}

pub(super) fn aim_rotation(eye: Option<&crate::game::camera_mode::Look>, aim: &AimTracker) -> Quat {
    let pitch = eye.map_or(aim.pitch, |view| {
        (view.rotation() * Vec3::NEG_Z).y.asin().clamp(-0.94, 0.92)
    });
    Quat::from_rotation_y(aim.owner_yaw + aim.yaw) * Quat::from_rotation_x(-pitch)
}

/// Corrective steps a placement may take to leave the body and come within reach.
const SETTLE_STEPS: usize = 4;
/// The largest single corrective step (meters).
const SETTLE_STEP: f32 = 0.12;
/// A placement is valid when no weapon volume is deeper than this in the body …
const CLEAR_DEPTH: f32 = 0.008;
/// … and the primary palm is within this of a comfortable reach.
const REACH_SLACK: f32 = 0.02;

/// What placing the weapon needs to know about the holder this frame.
pub(super) struct Holder<'a> {
    pub bones: &'a AimBones,
    pub sockets: &'a ResolvedSockets,
    /// The human's measured volumes and the mount's torso and neck while seated.
    pub around: Surroundings<'a>,
    pub aim: &'a AimTracker,
    pub eye: Option<&'a crate::game::camera_mode::Look>,
    /// Most the carrying arm's elbow swivel and grip roll may turn this frame (radians).
    pub step: f32,
}

/// The held weapon this frame.
pub(super) struct Held<'a> {
    pub entity: Entity,
    pub sockets: Option<&'a ResolvedSockets>,
    pub asset_id: &'a str,
    /// The weapon's local transform on its attach socket while the pose is out: the socket's own
    /// (identity), or its mounted rest carry.
    pub carry: Transform,
}

/// The weapon's local transform `weight` of the way from `carry` to `posed`.
pub(super) fn blend(carry: Transform, posed: Transform, weight: f32) -> Transform {
    Transform {
        translation: carry.translation.lerp(posed.translation, weight),
        rotation: carry.rotation.slerp(posed.rotation, weight).normalize(),
        scale: carry.scale.lerp(posed.scale, weight),
    }
}

/// What placing the weapon did: its world transform and whether the placement was valid.
#[derive(Clone, Copy, Debug)]
pub(super) struct Placed {
    pub world: GlobalTransform,
    pub primary: Reached,
    /// Deepest weapon volume left inside the body after settling (meters).
    pub depth: f32,
    pub valid: bool,
    /// The carrying hand's own work while a choreography has it off its grip.
    pub free: Option<FreeHand>,
}

/// The carrying hand following its keys: its finger pose, contact phase and palm miss.
#[derive(Clone, Copy, Debug)]
pub(super) struct FreeHand {
    pub pose: HandPose,
    pub phase: ContactPhase,
    pub miss: f32,
    pub contact: f32,
}

/// The weapon's last valid placement relative to the primary shoulder, in the aim's heading, kept
/// so a frame the settle cannot solve falls back to it instead of showing an impossible pose.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct LastValid {
    offset: Option<(Vec3, Quat)>,
}

/// Settled stroke placement in world space before touching arm bones or the cheek weld.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    pub origin: Vec3,
    pub rotation: Quat,
    pub palm_in_weapon: Transform,
    pub palm: Vec3,
    pub pole: Vec3,
    pub depth: f32,
    pub valid: bool,
    pub hold: f32,
    pub scale: Vec3,
    pub attach: Entity,
}

impl Plan {
    pub(super) fn world(&self) -> GlobalTransform {
        GlobalTransform::from(
            Transform::from_translation(self.origin)
                .with_rotation(self.rotation)
                .with_scale(self.scale),
        )
    }
}

fn trunk_volumes(
    holder: &Holder,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Vec<Capsule> {
    let world = |bone: super::volumes::Bone| {
        compose_to_world(bone.entity(holder.bones), parents, transforms)
            .map(|g| holder.around.frame(g))
    };
    let mut out: Vec<Capsule> = VOLUMES
        .body(holder.around.body_id)
        .iter()
        .filter(|c| c.part != Part::Arm)
        .filter_map(|c| place_body(c, world))
        .collect();
    out.extend(holder.around.mount.into_iter().flatten());
    out
}

/// Bring the cheek to the stock, taking back what would put the head inside the weapon.
#[allow(clippy::too_many_arguments)]
pub(super) fn rest_cheek(
    bones: &AimBones,
    around: &Surroundings,
    profile: &Profile,
    weapon: &GlobalTransform,
    weapon_asset: &str,
    weight: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) {
    if weight <= 1e-4 {
        return;
    }
    let Some(cheek) = profile.cheek else {
        return;
    };
    let volumes = VOLUMES.weapon(weapon_asset);
    let placed: Vec<Capsule> = volumes.iter().map(|c| place_weapon(c, weapon)).collect();
    let bend = super::stance::weld(
        bones,
        profile.primary,
        weapon.transform_point(cheek.at),
        cheek.max,
        weight,
        parents,
        transforms,
    );
    let head_overlap = |transforms: &Query<&mut Transform>| {
        let world = |bone: super::volumes::Bone| {
            compose_to_world(bone.entity(bones), parents, transforms).map(|g| around.frame(g))
        };
        let head: Vec<Capsule> = VOLUMES
            .body(around.body_id)
            .iter()
            .filter(|c| c.name.starts_with("head"))
            .filter_map(|c| place_body(c, world))
            .collect();
        push_out(&placed, &head, Vec3::Y).1
    };
    for _ in 0..3 {
        if head_overlap(transforms) <= CLEAR_DEPTH {
            return;
        }
        super::stance::unweld(bones, bend, 1.0 / 3.0, parents, transforms);
    }
}

pub(super) fn pull_within(shoulder: Vec3, point: Vec3, longest: f32) -> Vec3 {
    let to = point - shoulder;
    let distance = to.length();
    if distance > longest {
        -to / distance * (distance - longest)
    } else {
        Vec3::ZERO
    }
}

/// Settle the weapon placement for `stroke` in world space without moving any arm bone.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan(
    holder: &Holder,
    held: &Held,
    profile: &Profile,
    stroke: WeaponStroke,
    last: &mut LastValid,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Plan> {
    let primary = arm(holder.bones, profile.primary);
    let attach = *holder.sockets.entities.get(primary.attach)?;
    if parents.get(held.entity).ok()?.parent() != attach {
        return None;
    }
    let shoulder = compose_to_world(primary.upper, parents, transforms)?.translation();
    let support_shoulder = compose_to_world(
        arm(holder.bones, other(profile.primary)).upper,
        parents,
        transforms,
    )?
    .translation();
    let chest = chest_frame(holder.bones, parents, transforms)?;
    let aim = aim_rotation(holder.eye, holder.aim);
    let (offset, turn) = weapon_motion(profile, stroke);
    let ready_rotation = aim * Quat::from_rotation_z(profile.roll);
    let rotation = aim * turn_rotation(turn) * Quat::from_rotation_z(profile.roll);
    let palm_in_weapon = weapon_palm(
        held.entity,
        held.sockets,
        "hand_primary",
        profile.palm_primary,
        parents,
        transforms,
    );
    // Ready: the weapon's contact point on the body point; the choreography then moves the
    // primary palm in the aim basis and turns the weapon about it.
    let point = profile.ready.point.unwrap_or(palm_in_weapon.translation);
    let anchor = match profile.ready.from {
        ReadyFrom::Shoulder => shoulder + chest * profile.ready.at,
        ReadyFrom::Head => {
            compose_to_world(holder.bones.head, parents, transforms)?.translation()
                + aim * profile.ready.at
        }
    };
    let ready_palm = anchor + ready_rotation * (palm_in_weapon.translation - point);
    let palm = ready_palm + aim * offset;
    let mut origin = palm - rotation * palm_in_weapon.translation;

    let scale = compose_to_world(attach, parents, transforms)?.scale();
    let weapon_volumes = VOLUMES.weapon(held.asset_id);
    let body = trunk_volumes(holder, parents, transforms);
    let body_palm = body_palm(holder.sockets, &primary, parents, transforms);
    let palm_reach = super::anatomy::reach(primary.upper_len, primary.lower_len)
        + body_palm.map_or(0.0, |p| p.translation.length());
    let support_palm = weapon_palm(
        held.entity,
        held.sockets,
        "hand_support",
        profile.palm_support,
        parents,
        transforms,
    );
    // Off its grip the carrying hand no longer holds the weapon in its reach; the support hand
    // does, in full.
    let hold = hand_ik::primary_hold(profile, Some(stroke));
    // The support arm keeps within reach the place its hand holds now (the barrel while
    // reloading), and nothing once its keys leave the weapon.
    let travel = |joint| joint_travel(profile, Some(stroke), joint);
    let hold_frame = hand_ik::Frame {
        weapon: held.entity,
        weapon_world: GlobalTransform::IDENTITY,
        weapon_sockets: held.sockets,
        body: holder.sockets,
        resting: support_palm,
        travel: &travel,
    };
    let (support_at, support_holds) = hand_ik::weapon_hold(
        profile,
        Some(stroke),
        Role::Support,
        &hold_frame,
        parents,
        transforms,
    );
    let mut depth = 0.0;
    for _ in 0..SETTLE_STEPS {
        let world = GlobalTransform::from(
            Transform::from_translation(origin)
                .with_rotation(rotation)
                .with_scale(scale),
        );
        let placed: Vec<Capsule> = weapon_volumes
            .iter()
            .map(|c| place_weapon(c, &world))
            .collect();
        let (push, deepest) = push_out(&placed, &body, chest * Vec3::Z);
        depth = deepest;
        let primary_pull = pull_within(
            shoulder,
            world.transform_point(palm_in_weapon.translation),
            palm_reach,
        ) * hold;
        // Two-handed weapons keep their support grip within the other arm's reach too, softly:
        // the primary contact and the body clearance win.
        let support_pull = pull_within(
            support_shoulder,
            world.transform_point(support_at),
            palm_reach,
        ) * (1.0 - 0.5 * hold)
            * support_holds;
        let step = push + primary_pull + support_pull;
        if step.length() < 1e-3 {
            break;
        }
        origin += step.clamp_length_max(SETTLE_STEP);
    }

    let valid_now = depth <= CLEAR_DEPTH
        && (hold < 1.0
            || (origin + rotation * palm_in_weapon.translation).distance(shoulder)
                <= palm_reach + REACH_SLACK);
    let heading = Quat::from_rotation_y(holder.aim.owner_yaw + holder.aim.yaw);
    let (origin, rotation) = match (valid_now, last.offset) {
        (true, _) => {
            last.offset = Some((
                heading.inverse() * (origin - shoulder),
                heading.inverse() * rotation,
            ));
            (origin, rotation)
        }
        (false, Some((offset, turn))) => (shoulder + heading * offset, heading * turn),
        (false, None) => (origin, rotation),
    };

    let settled = GlobalTransform::from(
        Transform::from_translation(origin)
            .with_rotation(rotation)
            .with_scale(scale),
    );
    Some(Plan {
        origin,
        rotation,
        palm_in_weapon,
        palm: settled.transform_point(palm_in_weapon.translation),
        pole: aim * profile.primary_elbow,
        depth,
        valid: valid_now,
        hold,
        scale,
        attach,
    })
}

/// Place the weapon and its carrying hand for `stroke`.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    holder: &Holder,
    held: &Held,
    profile: &Profile,
    stroke: WeaponStroke,
    weight: f32,
    last: &mut LastValid,
    primary_arm: &mut ArmMemory,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Placed> {
    let planned = plan(holder, held, profile, stroke, last, parents, transforms)?;
    let primary = arm(holder.bones, profile.primary);
    let body_palm = body_palm(holder.sockets, &primary, parents, transforms);
    let settled = planned.world();
    let target = Transform::from_translation(planned.palm)
        .with_rotation(planned.rotation * planned.palm_in_weapon.rotation);
    rest_cheek(
        holder.bones,
        &holder.around,
        profile,
        &settled,
        held.asset_id,
        weight,
        parents,
        transforms,
    );
    let guard = ArmGuard::around(
        holder.bones,
        &holder.around,
        profile.primary,
        parents,
        transforms,
    );
    let recall = Recall {
        memory: primary_arm,
        step: holder.step,
        guard: guard.as_ref(),
    };
    if planned.hold < 1.0 {
        let free = Free {
            holder,
            held,
            primary: &primary,
            palm: planned.palm_in_weapon,
            pole: planned.pole,
            attach: planned.attach,
            settled,
            depth: planned.depth,
            valid: planned.valid,
        };
        return free_hand(
            &free, profile, stroke, weight, None, recall, parents, transforms,
        );
    }
    let grip = grip_world(&profile.palm_primary, &planned.palm_in_weapon, &settled);
    let reached = reach_palm(
        &primary,
        body_palm,
        target,
        grip.as_ref(),
        planned.pole,
        weight,
        Some(recall),
        parents,
        transforms,
    )?;
    // The weapon is carried by the palm the arm reached: it moves with the palm from where the
    // palm was asked to be (turned round its grip), so the grip never slides in the hand. The
    // attach socket hangs from that hand, so it is read again after the arm moved.
    let attach_world = compose_to_world(planned.attach, parents, transforms)?;
    let (_, palm_rotation, palm_at) = reached.palm.to_scale_rotation_translation();
    let palm_now =
        GlobalTransform::from(Transform::from_translation(palm_at).with_rotation(palm_rotation));
    let held_target = grip.map_or(target, |g| g.turn(target, reached.roll));
    let world = palm_now * GlobalTransform::from(held_target.compute_affine().inverse()) * settled;
    // While the pose fades in or out the weapon blends from its carry to the aim.
    let posed = world.reparented_to(&attach_world);
    let local = blend(held.carry, posed, weight);
    let mut tf = transforms.get_mut(held.entity).ok()?;
    *tf = local;
    Some(Placed {
        world: attach_world * GlobalTransform::from(local),
        primary: reached,
        depth: planned.depth,
        valid: planned.valid,
        free: None,
    })
}

/// Transition between an off-grip choreography (`hold < 1.0`) and a rest carry: places the weapon
/// at `blended` and blends the carrying hand's palm toward `rest_palm`.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_blended_free(
    holder: &Holder,
    held: &Held,
    profile: &Profile,
    stroke: WeaponStroke,
    planned: &Plan,
    blended: GlobalTransform,
    rest_palm: Transform,
    pose_weight: f32,
    carry_weight: f32,
    primary_arm: &mut ArmMemory,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Placed> {
    let primary = arm(holder.bones, profile.primary);
    let guard = ArmGuard::around(
        holder.bones,
        &holder.around,
        profile.primary,
        parents,
        transforms,
    );
    let free = Free {
        holder,
        held,
        primary: &primary,
        palm: planned.palm_in_weapon,
        pole: planned.pole,
        attach: planned.attach,
        settled: blended,
        depth: planned.depth,
        valid: planned.valid,
    };
    let recall = Recall {
        memory: primary_arm,
        step: holder.step,
        guard: guard.as_ref(),
    };
    free_hand(
        &free,
        profile,
        stroke,
        carry_weight,
        Some((rest_palm, pose_weight)),
        recall,
        parents,
        transforms,
    )
}

/// What the carrying hand needs to work off its grip.
struct Free<'a> {
    holder: &'a Holder<'a>,
    held: &'a Held<'a>,
    primary: &'a Arm,
    /// Its resting palm on the weapon (asset frame).
    palm: Transform,
    pole: Vec3,
    attach: Entity,
    /// Where the choreography and the clearance put the weapon, and how well.
    settled: GlobalTransform,
    depth: f32,
    valid: bool,
}

/// The carrying hand off its grip: the weapon stays where it settled, and the hand follows its
/// keys like the support hand does. When `blend_to_rest` is `Some((rest_palm, pose_weight))`,
/// the hand blends between its keys and `rest_palm` as the pose eases out.
#[allow(clippy::too_many_arguments)]
fn free_hand(
    free: &Free,
    profile: &Profile,
    stroke: WeaponStroke,
    weight: f32,
    blend_to_rest: Option<(Transform, f32)>,
    recall: Recall,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Placed> {
    let settled = free.settled;
    let travel = |joint| joint_travel(profile, Some(stroke), joint);
    let frame = hand_ik::Frame {
        weapon: free.held.entity,
        weapon_world: settled,
        weapon_sockets: free.held.sockets,
        body: free.holder.sockets,
        resting: free.palm,
        travel: &travel,
    };
    let mut goal = hand_ik::goal(
        profile,
        Some(stroke),
        Role::Primary,
        &frame,
        parents,
        transforms,
    );
    if let Some((rest_palm, pose_weight)) = blend_to_rest {
        let to_rest = 1.0 - pose_weight.clamp(0.0, 1.0);
        goal.at = goal.at.lerp(rest_palm.translation, to_rest);
        goal.rotation = Some(
            goal.rotation
                .map_or(rest_palm.rotation, |r| r.slerp(rest_palm.rotation, to_rest))
                .normalize(),
        );
    }
    let reached = hand_ik::place_hand(
        free.primary,
        free.holder.sockets,
        &goal,
        None,
        free.pole,
        weight,
        Some(recall),
        parents,
        transforms,
    )?;
    let miss = reached
        .palm
        .translation()
        .distance(reached.target.translation);
    // The weapon hangs from the hand's attach socket: read it after the arm moved.
    let attach_world = compose_to_world(free.attach, parents, transforms)?;
    let posed = settled.reparented_to(&attach_world);
    let local = blend(free.held.carry, posed, weight);
    *transforms.get_mut(free.held.entity).ok()? = local;
    Some(Placed {
        world: attach_world * GlobalTransform::from(local),
        primary: reached,
        depth: free.depth,
        valid: free.valid,
        free: Some(FreeHand {
            pose: goal.fingers(miss),
            phase: goal.phase(miss),
            miss,
            contact: goal.contact,
        }),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_far_palm_is_pulled_back_exactly_to_the_reach() {
        use bevy::prelude::Vec3;
        let shoulder = Vec3::new(0.0, 1.4, 0.0);
        let far = Vec3::new(0.0, 1.4, 0.9);
        let pulled = far + super::pull_within(shoulder, far, 0.6);
        assert!((pulled.distance(shoulder) - 0.6).abs() < 1e-5);
        let near = Vec3::new(0.1, 1.3, 0.3);
        assert_eq!(
            super::pull_within(shoulder, near, 0.6),
            bevy::prelude::Vec3::ZERO
        );
    }
}
