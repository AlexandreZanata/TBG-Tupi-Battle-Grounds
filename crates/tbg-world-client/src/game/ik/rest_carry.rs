//! The unused weapon's rest carry (rest poses): while its holder rides or stands with no stroke, a
//! weapon whose profile gives a rest for that mode is carried there instead of where the clip's
//! hand holds it. The carry blends its rest, walk and run poses by the holder's gait (the mount's,
//! seated), lifts with each breath and sways with the stride; the weapon is kept out of its
//! holder's body and mount, and the carrying arm out of them too (`arm_clearance`), moving the
//! carry itself a little when no elbow can clear. The carrying arm reaches the palm that holds the
//! weapon there, with the grip the aim uses, and the weapon is carried by the palm actually
//! reached, so it never floats out of the hand. The weapon-led pose fades in and out over it.

use bevy::prelude::*;

use super::Gait;
use super::arm::{ArmMemory, Recall, reach_palm};
use super::arm_clearance::{ArmGuard, Contact, Surroundings};
use super::clearance::push_out;
use super::hand_ik::rest_elbow_pole;
use super::math::compose_to_world;
use super::volumes::{Capsule, Part, VOLUMES, place_body, place_weapon};
use super::weapon_pose::{arm, blend, body_palm, chest_frame, grip_world, weapon_palm};
use crate::assets::{AimBones, ResolvedSockets};
use crate::game::presentation::profile::{Profile, RestCarry, RestMode, Sway};

/// Below this weight the rest carry is out and the weapon hangs on its socket as authored.
pub(super) const REST_MIN: f32 = 0.002;

/// The most a held weapon is moved out of its holder's body or mount at rest (meters).
const WEAPON_PUSH_MAX: f32 = 0.08;
/// The most a held weapon is moved out of the body or mount mid-transition (meters).
pub(super) const TRANSITION_PUSH_MAX: f32 = 0.18;
/// The most the carry moves where no elbow keeps the arm clear (meters), how fast (m/s), and
/// the margin the arm must clear by before it moves back (hysteresis, as the shrug's).
const SHIFT_MAX: f32 = 0.05;
const SHIFT_RATE: f32 = 0.12;
const SHIFT_RELEASE: f32 = 0.01;
/// A run bobs this much more than a walk, swings and sways this much less: the weapon is held in.
const RUN_BOB: f32 = 1.6;
const RUN_SWING: f32 = 0.6;
/// At rest the body's weight drifts from foot to foot this slowly (radians per second), carrying
/// the hands a share of the stride's sideways sway.
const DRIFT_RATE: f32 = 0.9;
const DRIFT_SHARE: f32 = 0.35;

/// The rider and the weapon one rest carry moves.
pub(super) struct Carrier<'a> {
    pub bones: &'a AimBones,
    pub body: &'a ResolvedSockets,
    pub weapon: Entity,
    pub weapon_sockets: Option<&'a ResolvedSockets>,
    pub weapon_asset: &'a str,
    pub around: Surroundings<'a>,
}

/// What moves the carry besides its pose: the gait, the breath (`Living::breath`) and a clock.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motion {
    pub gait: Gait,
    pub breath: f32,
    pub clock: f32,
}

/// The carrying arm's memory and how far the carry has moved to keep it clear (in the frame of
/// the carry's socket, so it moves with the body).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct RestMemory {
    pub(super) shift: Vec3,
}

/// What one rest carry did: the weapon's world transform, how far the palm landed from the carry's
/// palm (meters) and how far it had to turn from it (radians), the arm's wrist range turning it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Carried {
    pub world: GlobalTransform,
    pub miss: f32,
    pub turn: f32,
}

/// A planned carry in world space before solving the arm: where its primary palm sits, how the
/// weapon is turned, its local palm frame, its elbow pole and its socket's rotation.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    pub palm: Vec3,
    pub rotation: Quat,
    pub palm_in_weapon: Transform,
    pub pole: Vec3,
    pub frame: Quat,
}

/// Plan the weapon's rest carry in world space without moving the arm yet.
pub(super) fn plan(
    carrier: &Carrier,
    profile: &Profile,
    mode: &RestMode,
    motion: Motion,
    shift: Vec3,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Plan> {
    let primary = arm(carrier.bones, profile.primary);
    let palm_in_weapon = weapon_palm(
        carrier.weapon,
        carrier.weapon_sockets,
        "hand_primary",
        profile.palm_primary,
        parents,
        transforms,
    );
    let pose = blended(carrier, mode, motion.gait, parents, transforms)?;
    let mut palm = pose.palm + pose.frame * (sway(&mode.sway, motion) + shift);
    let place = |palm: Vec3| {
        GlobalTransform::from(
            Transform::from_translation(palm - pose.rotation * palm_in_weapon.translation)
                .with_rotation(pose.rotation),
        )
    };
    palm += clear_weapon(carrier, &place(palm), WEAPON_PUSH_MAX, parents, transforms);
    let pole = match mode.elbow {
        Some(elbow) => pose.frame * elbow,
        None => rest_elbow_pole(carrier.bones, &primary, parents, transforms)?,
    };
    Some(Plan {
        palm,
        rotation: pose.rotation,
        palm_in_weapon,
        pole,
        frame: pose.frame,
    })
}

/// Reach a planned weapon `(palm, rotation)` with `primary` and `primary_arm`, attach the weapon
/// to the palm actually reached (blended from its attach socket by `carry_weight`), and update
/// `shift` when `track_shift` is true.
#[allow(clippy::too_many_arguments)]
pub(super) fn solve_plan(
    carrier: &Carrier,
    profile: &Profile,
    plan: &Plan,
    carry_weight: f32,
    blend_carry: Transform,
    primary_arm: &mut ArmMemory,
    shift: Option<&mut Vec3>,
    dt: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<(Carried, super::arm::Reached)> {
    let primary = arm(carrier.bones, profile.primary);
    let attach = *carrier.body.entities.get(primary.attach)?;
    let placed = GlobalTransform::from(
        Transform::from_translation(plan.palm - plan.rotation * plan.palm_in_weapon.translation)
            .with_rotation(plan.rotation),
    );
    let target = Transform::from_translation(plan.palm)
        .with_rotation(plan.rotation * plan.palm_in_weapon.rotation);
    let grip = grip_world(&profile.palm_primary, &plan.palm_in_weapon, &placed);
    let guard = ArmGuard::around(
        carrier.bones,
        &carrier.around,
        primary.side,
        parents,
        transforms,
    );
    let reached = reach_palm(
        &primary,
        body_palm(carrier.body, &primary, parents, transforms),
        target,
        grip.as_ref(),
        plan.pole,
        carry_weight,
        Some(Recall {
            memory: primary_arm,
            step: super::arm::CHOICE_RATE * dt,
            guard: guard.as_ref(),
        }),
        parents,
        transforms,
    )?;
    if let Some(shift) = shift {
        *shift = shifted(*shift, reached.contact, plan.frame, dt);
    }
    // The weapon is carried by the palm the arm reached, turned round the grip; the attach socket
    // hangs from that hand, so it is read after the arm moved.
    let attach_world = compose_to_world(attach, parents, transforms)?;
    let (_, palm_rotation, palm_at) = reached.palm.to_scale_rotation_translation();
    let palm_now =
        GlobalTransform::from(Transform::from_translation(palm_at).with_rotation(palm_rotation));
    let held_target = grip.map_or(target, |g| g.turn(target, reached.roll));
    let world = palm_now * GlobalTransform::from(held_target.compute_affine().inverse()) * placed;
    let local = blend(
        blend_carry,
        world.reparented_to(&attach_world),
        carry_weight,
    );
    *transforms.get_mut(carrier.weapon).ok()? = local;
    let carried = Carried {
        world: attach_world * GlobalTransform::from(local),
        miss: palm_at.distance(held_target.translation),
        turn: palm_rotation.angle_between(held_target.rotation),
    };
    Some((carried, reached))
}

/// Carries the weapon in `mode` by `weight`; returns the weapon's local transform on its attach
/// socket, which the weapon-led pose blends from while it fades in or out, and how well the arm
/// met the carry.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    carrier: &Carrier,
    profile: &Profile,
    mode: &RestMode,
    motion: Motion,
    weight: f32,
    primary_arm: &mut ArmMemory,
    memory: &mut RestMemory,
    dt: f32,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Carried> {
    let planned = plan(
        carrier,
        profile,
        mode,
        motion,
        memory.shift,
        parents,
        transforms,
    )?;
    solve_plan(
        carrier,
        profile,
        &planned,
        weight,
        Transform::IDENTITY,
        primary_arm,
        Some(&mut memory.shift),
        dt,
        parents,
        transforms,
    )
    .map(|(carried, _)| carried)
}

/// A carry's weapon frame in world space: where its primary palm sits and how it is turned.
struct Pose {
    palm: Vec3,
    rotation: Quat,
    /// The first carry's socket, whose frame the sway and the shift are in.
    frame: Quat,
}

/// The rest, walk and run carries blended by the gait, as the clips blend: positions in line,
/// rotations by a normalized weighted sum (the carries of one mode are close).
fn blended(
    carrier: &Carrier,
    mode: &RestMode,
    gait: Gait,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Pose> {
    let weights = gait.weights();
    let mut palm = Vec3::ZERO;
    let mut sum = Vec4::ZERO;
    let mut total = 0.0;
    let mut frame = None;
    for (carry, weight) in mode.carries().into_iter().zip(weights) {
        if weight <= 1e-3 {
            continue;
        }
        let (at, rotation, socket) = placed(carrier, carry, parents, transforms)?;
        frame.get_or_insert(socket);
        let q = Vec4::from(rotation);
        // Keep every rotation on the first one's hemisphere before summing.
        let q = if sum.dot(q) < 0.0 { -q } else { q };
        palm += at * weight;
        sum += q * weight;
        total += weight;
    }
    (total > 1e-3).then_some(())?;
    Some(Pose {
        palm: palm / total,
        rotation: Quat::from_vec4(sum).normalize(),
        frame: frame?,
    })
}

/// One carry in world space: its palm point, the weapon's rotation and its frame's rotation. The
/// frame is a body socket's, or for `pelvis` the pelvis joint turned with the chest
/// (`chest_frame`), which stands the same way seated and standing, where the pelvis bone and its
/// sockets tilt with the clip.
fn placed(
    carrier: &Carrier,
    carry: &RestCarry,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<(Vec3, Quat, Quat)> {
    let socket = if carry.at == "pelvis" {
        let at = compose_to_world(carrier.bones.pelvis, parents, transforms)?.translation();
        let chest = chest_frame(carrier.bones, parents, transforms)?;
        GlobalTransform::from(Transform::from_translation(at).with_rotation(chest))
    } else {
        compose_to_world(
            *carrier.body.entities.get(carry.at.as_str())?,
            parents,
            transforms,
        )?
    };
    Some((
        // A customized body carries at its own size and girth (ADR-0044).
        socket.transform_point(carry.offset * carrier.around.fit),
        (socket.rotation() * carry.rotation).normalize(),
        socket.rotation(),
    ))
}

/// The carry's discreet motion in its socket's frame (+X the holder's left, +Y up, +Z forward):
/// a lift and a touch forward with the breath; a sideways sway, a bob at each footfall and a
/// swing with the stride; at rest, a slow drift of the body's weight.
fn sway(sway: &Sway, motion: Motion) -> Vec3 {
    let Gait { moving, run, phase } = motion.gait;
    let stride = phase * std::f32::consts::TAU;
    let bob = 1.0 + (RUN_BOB - 1.0) * run;
    let swing = 1.0 + (RUN_SWING - 1.0) * run;
    let step = sway.step;
    let stepping = Vec3::new(
        step.x * swing * stride.sin(),
        step.y * bob * (2.0 * stride).sin(),
        step.z * swing * stride.cos(),
    ) * moving;
    let drift =
        Vec3::X * (step.x * DRIFT_SHARE * (motion.clock * DRIFT_RATE).sin()) * (1.0 - moving);
    let breath = Vec3::new(0.0, 1.0, 0.3) * (sway.breath * motion.breath);
    stepping + drift + breath
}

/// The translation that takes the weapon at `world` out of its holder's trunk, legs and mount,
/// at most `max_push`.
pub(super) fn clear_weapon(
    carrier: &Carrier,
    world: &GlobalTransform,
    max_push: f32,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Vec3 {
    let weapon: Vec<Capsule> = VOLUMES
        .weapon(carrier.weapon_asset)
        .iter()
        .map(|c| place_weapon(c, world))
        .collect();
    if weapon.is_empty() {
        return Vec3::ZERO;
    }
    let bone = |b: super::volumes::Bone| {
        compose_to_world(b.entity(carrier.bones), parents, transforms)
            .map(|g| carrier.around.frame(g))
    };
    let mut body: Vec<Capsule> = VOLUMES
        .body(carrier.around.body_id)
        .iter()
        .filter(|c| c.part != Part::Arm)
        .filter_map(|c| place_body(c, bone))
        .collect();
    body.extend(carrier.around.mount.into_iter().flatten());
    let forward = chest_frame(carrier.bones, parents, transforms).map_or(Vec3::Z, |c| c * Vec3::Z);
    push_out(&weapon, &body, forward)
        .0
        .clamp_length_max(max_push)
}

/// The carry's shift after this frame: out along the arm's contact while the arm presses into a
/// volume no swivel or shrug cleared, held near contact, back toward nothing once clear by
/// `SHIFT_RELEASE`; at most `SHIFT_RATE` per second and `SHIFT_MAX` in all.
fn shifted(shift: Vec3, contact: Option<Contact>, frame: Quat, dt: f32) -> Vec3 {
    let step = SHIFT_RATE * dt;
    match contact {
        Some(c) if c.depth > 0.0 => {
            let away = frame.inverse() * c.away;
            (shift + away * c.depth.min(step)).clamp_length_max(SHIFT_MAX)
        }
        Some(c) if c.depth > -SHIFT_RELEASE => shift,
        _ => shift - shift.clamp_length_max(step),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ik::arm_clearance::Region;

    fn walking(phase: f32) -> Gait {
        Gait {
            moving: 1.0,
            run: 0.0,
            phase,
        }
    }

    #[test]
    fn the_carry_sways_with_the_stride_and_breath_and_stays_discreet() {
        // Rest poses: secondary motion is a few millimeters to a centimeter or two, never a swing.
        let sway_of = |gait: Gait, breath: f32| {
            sway(
                &Sway::default(),
                Motion {
                    gait,
                    breath,
                    clock: 0.0,
                },
            )
        };
        assert!(sway_of(Gait::default(), 0.0).length() < 1e-6);
        let inhaled = sway_of(Gait::default(), 1.0);
        assert!(inhaled.y > 0.004 && inhaled.length() < 0.01, "{inhaled}");
        let mut largest = 0.0_f32;
        let mut previous = sway_of(walking(0.0), 0.5);
        for i in 1..=120 {
            let now = sway_of(walking(i as f32 / 120.0), 0.5);
            largest = largest.max(now.length());
            // Continuous over the stride: no jump between neighbouring phases.
            assert!(now.distance(previous) < 0.002, "{i}");
            previous = now;
        }
        assert!(largest > 0.008 && largest < 0.025, "{largest}");
    }

    #[test]
    fn the_carry_moves_out_only_while_the_arm_presses_and_returns_once_clear() {
        let contact = |depth: f32| Contact {
            depth,
            away: Vec3::X,
            region: Region::Abdomen,
        };
        let dt = 1.0 / 60.0;
        let mut shift = Vec3::ZERO;
        for _ in 0..600 {
            shift = shifted(shift, Some(contact(0.03)), Quat::IDENTITY, dt);
        }
        assert!((shift.length() - SHIFT_MAX).abs() < 1e-4 && shift.x > 0.0);
        // Near contact it holds: no back and forth at the edge.
        assert_eq!(
            shifted(shift, Some(contact(-0.005)), Quat::IDENTITY, dt),
            shift
        );
        let mut frames = 0;
        while shift.length() > 0.0 {
            shift = shifted(shift, Some(contact(-0.05)), Quat::IDENTITY, dt);
            frames += 1;
            assert!(frames < 120);
        }
        // It moves at most `SHIFT_RATE` a second.
        let one = shifted(Vec3::ZERO, Some(contact(0.5)), Quat::IDENTITY, dt);
        assert!(one.length() <= SHIFT_RATE * dt + 1e-6);
    }
}
