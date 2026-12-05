//! Analytical two-bone leg IK (stirrups) and the weapon contact chain (ART-015 V2, `MOTION03`,
//! `MOTION06`, `MOTION12`): stance → weapon placement with body clearance and reach → primary
//! arm (the weapon follows its palm) → support arm on its profile's keys → hand poses.

mod anatomy;
mod arm;
pub(in crate::game) mod arm_clearance;
mod hand_ik;
mod rest_carry;
mod stance;
mod weapon_pose;
pub(in crate::game) use hand_ik::ContactPhase;
pub(in crate::game) use weapon_pose::WeaponStroke;
mod bone_frames;
mod clearance;
mod leg_ik;
mod math;
pub(in crate::game) mod volumes;
pub(in crate::game) use bone_frames::{BoneFrames, apply_writes};
pub(in crate::game) use math::{compose_to_world_ref, solve_two_bone_positions};

#[cfg(test)]
mod tests;

use bevy::{prelude::*, utils::Parallel};

use super::{
    mount_profile::MountProfile,
    presentation::{
        self,
        hands::HandPose,
        profile::{Profile, RestSupport, Side},
    },
    secondary_motion::AnimLodTier,
};
use crate::assets::{AimBones, AssetInstance, ResolvedSockets};

/// Live animation & IK microsecond timings + LOD counts exposed to F8 Diagnostic Lab.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub(super) struct MotionPerfStats {
    pub secondary_us: u32,
    pub aim_us: u32,
    pub ik_us: u32,
    pub lod_local: u16,
    pub lod_near: u16,
    pub lod_mid: u16,
    pub lod_far: u16,
    pub active_leg_ik: u16,
    pub active_hand_ik: u16,
    pub local_palm_error_mm: Option<f32>,
}

/// What the weapon contact chain reached this frame, for diagnostics and the Pose Lab dump.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct ContactReport {
    /// Deepest weapon volume left inside the body or mount (meters).
    pub weapon_depth: f32,
    /// The settle found a clear, reachable placement (else the last valid one was shown).
    pub placement_valid: bool,
    pub primary_short: f32,
    pub primary_strain: f32,
    /// The carrying hand's phase and palm miss while a choreography has it off its grip
    /// (`Supporting` and 0 while it holds its grip).
    pub primary_phase: ContactPhase,
    pub primary_miss: f32,
    pub primary_contact: f32,
    pub support_phase: ContactPhase,
    pub support_miss: f32,
    pub support_contact: f32,
    pub support_short: f32,
    pub support_strain: f32,
    /// Wrists the palms asked for (flexion, radial deviation, twist; radians), primary first.
    pub wrists: [[f32; 3]; 2],
    /// How far the rest carry's palm landed from its carry (meters) and turned from it (radians).
    pub rest_miss: f32,
    pub rest_turn: f32,
}

/// Which target drives the rider's support hand.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::game) enum OffhandTarget {
    #[default]
    None,
    /// Aim, shot and reload: the weapon's support palm and its profile's keys.
    WeaponForend,
    /// Relaxed mount riding: rest palm cleanly onto `socket_saddle_horn`.
    SaddleHorn,
}

/// The holder's gait (its mount's, seated), for the rest carry's walk and run poses and its sway:
/// how far it moves and runs (0..1, as the locomotion clips blend) and its stride phase (0..1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::game) struct Gait {
    pub moving: f32,
    pub run: f32,
    pub phase: f32,
}

impl Gait {
    /// The weights of the rest, walk and run carries, summing to one.
    pub(in crate::game) fn weights(self) -> [f32; 3] {
        let moving = self.moving.clamp(0.0, 1.0);
        let run = self.run.clamp(0.0, 1.0);
        [1.0 - moving, moving * (1.0 - run), moving * run]
    }
}

/// Transition clocks (seconds): smoothstep across `rest <-> stroke` and `clip <-> rest_carry`.
const POSE_IN_S: f32 = 0.24;
const POSE_OUT_S: f32 = hand_ik::HANDOVER_S;
const CARRY_IN_S: f32 = 0.45;
const CARRY_OUT_S: f32 = 0.24;

/// Per-rider IK inputs updated each frame by `riders::pose`.
#[derive(Component, Default, Clone, Copy, Debug)]
pub(in crate::game) struct RiderIkState {
    pub lod: AnimLodTier,
    /// Rendered saddle entity whose `ResolvedSockets` provide live stirrup and horn coordinates.
    pub saddle_entity: Option<Entity>,
    /// Rendered active weapon entity whose `ResolvedSockets` provide its palm and reload sockets.
    pub weapon_entity: Option<Entity>,
    pub weapon_id: u8,
    pub stroke: Option<WeaponStroke>,
    pub stowed: bool,
    /// The holder's gait, for the rest carry.
    pub gait: Gait,
    /// Mounting or dismounting: the rest carry eases out, so it never swaps between its seated
    /// and standing poses mid-climb.
    pub transition: bool,
    adjusted_weapon: Option<Entity>,
    last_weapon: Option<(Entity, u8)>,
    /// Target leg IK weight (1.0 when seated, 0.0 when dismounting/on foot).
    pub leg_target_weight: f32,
    pub leg_weight: f32,
    pub right_leg_factor: f32,
    cached_changes: Option<[Quat; JOINTS]>,
    /// Linear progress and smoothstep weight of the weapon-led arm pose (`0` rest, `1` stroke).
    pose_t: f32,
    pose_weight: f32,
    last_stroke: Option<WeaponStroke>,
    /// The last placement the settle could solve, shown while a frame cannot be.
    last_valid: weapon_pose::LastValid,
    /// Shared carrying arm memory across rest carry and weapon strokes, so elbows never flip.
    primary_arm: arm::ArmMemory,
    /// The support arm's last roll and swivel, so its elbow moves continuously.
    support_arm: arm::ArmMemory,
    /// The support palm's way between the weapon and the saddle horn.
    handover: hand_ik::Handover,
    /// Linear progress and smoothstep weight of the carrying arm's IK (`0` clip, `1` carried).
    carry_t: f32,
    carry_weight: f32,
    /// How far the rest carry shifted to clear the trunk.
    rest: rest_carry::RestMemory,
    /// Seconds this body has been solved, for the rest carry's slow drift.
    clock: f32,
    /// What the contact chain reached on its last solved frame.
    pub report: ContactReport,
    /// The socket-driven weapon whose arm deltas the cache holds.
    cached_pose_weapon: Option<(Entity, u8)>,
    detail: f32,
    /// Active off-hand target mode (`WeaponForend` vs `SaddleHorn`).
    pub offhand_target: OffhandTarget,
    /// Weapon id and normalized authoritative reload stroke.
    pub reload: Option<(u8, f32)>,
    /// Target off-hand IK weight.
    pub offhand_target_weight: f32,
    offhand_t: f32,
    offhand_level: f32,
    pub offhand_weight: f32,
    /// Mount family profile supplying torso exclusion capsule and knee pole hints.
    pub profile: Option<MountProfile>,
    /// Hand pose each hand should take this frame (left, right); `None` keeps the clip's fingers.
    pub hand_goal: [Option<HandPose>; 2],
    /// Last resolved world positions for F8 diagnostic gizmos.
    pub debug_stirrup_l: Option<Vec3>,
    pub debug_stirrup_r: Option<Vec3>,
    pub debug_grip_l: Option<Vec3>,
    /// The support elbow and the direction its solve bent it toward.
    pub debug_support_pole: Option<(Vec3, Vec3)>,
}

impl RiderIkState {
    /// How far the weapon-led arm pose is in (1) or faded out to the clip (0).
    pub(in crate::game) fn pose_weight(&self) -> f32 {
        self.pose_weight
    }

    /// How far the unused weapon's rest carry is in (1) or out (0).
    pub(in crate::game) fn rest_weight(&self) -> f32 {
        self.carry_weight * (1.0 - self.pose_weight)
    }

    /// How far each arm's shoulder is raised to clear the trunk (`arm::ArmMemory::shrug`): the
    /// carrying arm, the support arm, and the shared carrying arm slot.
    pub(in crate::game) fn shrugs(&self) -> [f32; 3] {
        [
            self.primary_arm.shrug(),
            self.support_arm.shrug(),
            self.primary_arm.shrug(),
        ]
    }

    /// Whether the holder sits on a mount: the rest carry takes its seated poses.
    fn seated(&self) -> bool {
        self.saddle_entity.is_some()
    }

    /// Advance the smoothstep timers for the stroke pose, rest carry and support hand.
    fn tick_clocks(&mut self, profile: &Profile, has_live_stroke: bool, dt: f32) {
        if self.stowed {
            self.pose_t = 0.0;
            self.pose_weight = 0.0;
            self.last_stroke = None;
            self.carry_t = 0.0;
            self.carry_weight = 0.0;
        } else {
            if has_live_stroke {
                self.pose_t = (self.pose_t + dt / POSE_IN_S).min(1.0);
            } else {
                self.pose_t = (self.pose_t - dt / POSE_OUT_S).max(0.0);
                if self.pose_t <= 0.0 {
                    self.last_stroke = None;
                }
            }
            self.pose_weight = presentation::timeline::smooth(self.pose_t);

            let has_carry = self.weapon_entity.is_some()
                && !self.transition
                && self.lod != AnimLodTier::Far
                && (profile.rest.mode(self.seated()).is_some()
                    || has_live_stroke
                    || self.last_stroke.is_some());
            if has_carry {
                self.carry_t = (self.carry_t + dt / CARRY_IN_S).min(1.0);
            } else {
                self.carry_t = (self.carry_t - dt / CARRY_OUT_S).max(0.0);
            }
            self.carry_weight = presentation::timeline::smooth(self.carry_t);
            if self.carry_weight < rest_carry::REST_MIN {
                self.carry_weight = 0.0;
            }
        }

        if self.offhand_target_weight > 0.01 {
            self.offhand_level = self.offhand_target_weight;
            self.offhand_t = (self.offhand_t + dt / hand_ik::HANDOVER_S).min(1.0);
        } else {
            self.offhand_t = (self.offhand_t - dt / hand_ik::HANDOVER_S).max(0.0);
            if self.offhand_t <= 0.0 {
                self.offhand_level = 0.0;
            }
        }
        self.offhand_weight = presentation::timeline::smooth(self.offhand_t) * self.offhand_level;
    }
}

/// Legs, the left and right arm chains from the clavicle (the arm clearance may raise it) to the
/// wrist, then the spine, neck and head the stance turns.
const JOINTS: usize = 17;
/// Without a socket-driven weapon only the legs and the arms at rest move off the clip: the hand
/// on the saddle horn or the resting weapon's support grip, and the arm carrying a rest carry.
const UNPOSED_JOINTS: usize = 12;

fn chain(bones: &AimBones) -> [Entity; JOINTS] {
    [
        bones.thigh_l,
        bones.shin_l,
        bones.thigh_r,
        bones.shin_r,
        bones.clavicle_l,
        bones.upperarm_l,
        bones.forearm_l,
        bones.hand_l,
        bones.clavicle_r,
        bones.upperarm_r,
        bones.forearm_r,
        bones.hand_r,
        bones.spine_01,
        bones.spine_02,
        bones.spine_03,
        bones.neck,
        bones.head,
    ]
}

/// The right arm's joints in `chain`.
const RIGHT_ARM: std::ops::Range<usize> = 8..12;

/// The arms (left, right) a body at rest moves off the clip: the hand on the saddle horn or on the
/// resting weapon's support grip, and the arm carrying a rest carry.
fn resting_arms(ik: &RiderIkState, profile: &Profile) -> [bool; 2] {
    let mut arms = [false; 2];
    if ik.offhand_target == OffhandTarget::SaddleHorn && ik.offhand_weight > 0.02 {
        arms[side_index(hand_ik::rest_side(ik, profile))] = true;
    }
    if ik.offhand_target == OffhandTarget::WeaponForend
        && ik.stroke.is_none()
        && ik.offhand_weight > 0.02
    {
        arms[side_index(weapon_pose::other(profile.primary))] = true;
    }
    if ik.rest_weight() > 0.0 {
        arms[side_index(profile.primary)] = true;
    }
    arms
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

/// The finger poses an armed body takes: the carrying hand always holds its weapon, the
/// trigger finger squeezes at the shot, and the support hand follows its solve.
fn hand_goals(
    ik: &RiderIkState,
    profile: &Profile,
    free: Option<&weapon_pose::FreeHand>,
    support: &hand_ik::Support,
) -> [Option<HandPose>; 2] {
    let mut goals = [None, None];
    if ik.weapon_entity.is_some() && !ik.stowed {
        let grip = match (free, ik.stroke) {
            (Some(free), _) => free.pose,
            (None, Some(WeaponStroke::Release(t))) if t < 0.12 => profile.grip_fire,
            _ => profile.grip_primary,
        };
        goals[side_index(profile.primary)] = Some(grip);
    }
    if let Some((side, pose)) = support.pose {
        goals[side_index(side)] = Some(pose);
    }
    goals
}

/// What one worker gathers while it solves its share of the riders.
#[derive(Default)]
pub(in crate::game) struct Tally {
    /// Riders per LOD tier, in `AnimLodTier` order.
    lod: [u16; 4],
    legs: u16,
    hands: u16,
    palm_error_mm: Option<f32>,
    writes: Vec<(Entity, Transform)>,
}

/// Per-frame inputs every rider's solve reads.
struct Shared<'a, 'w, 's, 'd, 'iw, 'is, 'id> {
    dt: f32,
    blend: f32,
    frame: u64,
    look: Option<&'a crate::game::camera_mode::Look>,
    sockets: &'a Query<'w, 's, &'d ResolvedSockets>,
    instances: &'a Query<'iw, 'is, &'id AssetInstance>,
}

/// The rider one solve poses.
#[derive(Clone, Copy)]
struct Rider<'a> {
    entity: Entity,
    bones: &'a AimBones,
    aim: &'a crate::game::riders::AimTracker,
    body_asset: Option<&'a AssetInstance>,
    living: Option<&'a crate::game::living::Living>,
    metrics: Option<&'a crate::appearance::BodyMetrics>,
}

/// Runs in `PostUpdate` after `aim_upper_body` and before `TransformSystems::Propagate`.
///
/// Riders are solved on several threads. Each one writes only its own skeleton and weapon and
/// reads its own bones and its mount's, which no rider IK writes, so every rider gets the same
/// pose as in a serial loop. The writes are applied after all solves.
#[allow(clippy::too_many_arguments)]
pub(super) fn solve_rider_ik(
    time: Res<Time>,
    look: Option<Res<crate::game::camera_mode::Look>>,
    mut frame_counter: Local<u64>,
    mut tallies: Local<Parallel<Tally>>,
    mut perf: ResMut<MotionPerfStats>,
    mut riders: Query<(
        Entity,
        &AimBones,
        &mut RiderIkState,
        &crate::game::riders::AimTracker,
        Option<&AssetInstance>,
        Option<&crate::game::living::Living>,
        Option<&crate::appearance::BodyMetrics>,
    )>,
    instances: Query<&AssetInstance>,
    sockets_q: Query<&ResolvedSockets>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let start = web_time::Instant::now();
    *frame_counter = frame_counter.wrapping_add(1);
    let dt = time.delta_secs().min(1.0 / 30.0);
    let shared = Shared {
        dt,
        blend: 1.0 - (-dt * 14.0).exp(),
        frame: *frame_counter,
        look: look.as_deref(),
        sockets: &sockets_q,
        instances: &instances,
    };
    riders.par_iter_mut().for_each_init(
        || {
            (
                tallies.borrow_local_mut(),
                BoneFrames::new(&parents, &transforms),
            )
        },
        |(tally, frames), (entity, bones, mut ik, aim, body_asset, living, metrics)| {
            let rider = Rider {
                entity,
                bones,
                aim,
                body_asset,
                living,
                metrics,
            };
            solve_rider(&shared, rider, &mut ik, tally, frames);
            frames.take_writes(&mut tally.writes);
        },
    );

    perf.lod_local = 0;
    perf.lod_near = 0;
    perf.lod_mid = 0;
    perf.lod_far = 0;
    perf.active_leg_ik = 0;
    perf.active_hand_ik = 0;
    perf.local_palm_error_mm = None;
    for tally in tallies.iter_mut() {
        perf.lod_local += tally.lod[AnimLodTier::Local as usize];
        perf.lod_near += tally.lod[AnimLodTier::Near as usize];
        perf.lod_mid += tally.lod[AnimLodTier::Mid as usize];
        perf.lod_far += tally.lod[AnimLodTier::Far as usize];
        perf.active_leg_ik += tally.legs;
        perf.active_hand_ik += tally.hands;
        if let Some(error) = tally.palm_error_mm {
            perf.local_palm_error_mm = Some(error);
        }
        apply_writes(&mut tally.writes, &mut transforms);
        let writes = std::mem::take(&mut tally.writes);
        *tally = Tally {
            writes,
            ..default()
        };
    }

    perf.ik_us = start.elapsed().as_micros() as u32;
}

/// One rider's legs, stance, weapon and support hand, written into `frames`.
fn solve_rider(
    shared: &Shared,
    rider: Rider,
    ik: &mut RiderIkState,
    tally: &mut Tally,
    frames: &mut BoneFrames,
) {
    let (dt, blend) = (shared.dt, shared.blend);
    let Rider {
        entity: rider_entity,
        bones,
        aim,
        body_asset,
        living,
        metrics,
    } = rider;
    tally.lod[ik.lod as usize] += 1;
    ik.leg_weight += (ik.leg_target_weight - ik.leg_weight) * blend;
    ik.handover.tick(dt);
    ik.clock += dt;
    ik.debug_stirrup_l = None;
    ik.debug_stirrup_r = None;
    ik.debug_grip_l = None;
    ik.debug_support_pole = None;

    let joints = chain(bones);
    let profile = presentation::profile::for_weapon(ik.weapon_id);
    let current_weapon = ik.weapon_entity.map(|w| (w, ik.weapon_id));
    if current_weapon != ik.last_weapon {
        if let Some((_, prev_id)) = ik.last_weapon
            && !ik.stowed
        {
            ik.carry_t = 0.0;
            ik.carry_weight = 0.0;
            ik.pose_t = 0.0;
            ik.pose_weight = 0.0;
            ik.last_stroke = None;
            ik.last_valid = weapon_pose::LastValid::default();
            ik.primary_arm = arm::ArmMemory::default();
            ik.support_arm = arm::ArmMemory::default();
            ik.rest = rest_carry::RestMemory::default();
            if presentation::profile::for_weapon(prev_id).primary != profile.primary {
                ik.handover.forget();
            }
        }
        ik.last_weapon = current_weapon;
    }
    let eye = shared
        .look
        .filter(|v| v.first && v.human == Some(rider_entity));
    let live = ik
        .stroke
        .filter(|_| !ik.stowed && (eye.is_some() || profile.third_person_pose));
    if live.is_some() {
        ik.last_stroke = live;
    }
    ik.tick_clocks(profile, live.is_some(), dt);
    let pose = live.or(ik.last_stroke);
    let posed_weapon = ik
        .weapon_entity
        .zip(pose)
        .map(|(weapon, _)| (weapon, ik.weapon_id));
    if posed_weapon != ik.cached_pose_weapon {
        // A cache taken under the weapon-led pose keeps the right arm's part of it only where
        // that arm is posed at rest too; a carrying arm the clip owns again returns to it.
        if ik.cached_pose_weapon.is_some()
            && !resting_arms(&ik, profile)[1]
            && let Some(cache) = ik.cached_changes.as_mut()
        {
            cache[RIGHT_ARM].fill(Quat::IDENTITY);
        }
        ik.cached_pose_weapon = None;
    }
    let rest_mode = profile.rest.mode(ik.seated());
    let rest_weapon = ik
        .weapon_entity
        .filter(|_| ik.carry_weight > 0.0 && rest_mode.is_some());
    let carried = posed_weapon.map(|(entity, _)| entity).or(rest_weapon);
    if let Some(adjusted) = ik.adjusted_weapon
        && Some(adjusted) != carried
    {
        if !ik.stowed
            && Some(adjusted) == ik.weapon_entity
            && let Some(transform) = frames.local_mut(adjusted)
        {
            *transform = Transform::IDENTITY;
        }
        ik.adjusted_weapon = None;
        // Another weapon (or none) brings other elbow poles: the arms choose afresh.
        ik.primary_arm = arm::ArmMemory::default();
        ik.support_arm = arm::ArmMemory::default();
        ik.rest = rest_carry::RestMemory::default();
    }
    let goal = if ik.lod == AnimLodTier::Far { 0.0 } else { 1.0 };
    ik.detail += (goal - ik.detail) * blend;
    if !ik.lod.run_procedural(shared.frame) || ik.detail < 0.002 {
        if let Some(cache) = ik.cached_changes
            && ik.detail >= 0.002
        {
            let count = if ik.cached_pose_weapon.is_some() {
                JOINTS
            } else {
                UNPOSED_JOINTS
            };
            for (&joint, delta) in joints[..count].iter().zip(cache) {
                if let Some(tf) = frames.local_mut(joint) {
                    tf.rotation =
                        (Quat::IDENTITY.slerp(delta, ik.detail) * tf.rotation).normalize();
                }
            }
        }
        if ik.detail < 0.002 {
            ik.hand_goal = [None, None];
        }
        return;
    }
    // Original slots are authored in the clip. Only an active socket-driven stroke owns both arms.
    let count = if posed_weapon.is_some() {
        JOINTS
    } else {
        UNPOSED_JOINTS
    };
    let joints = &joints[..count];
    let mut original = [Quat::IDENTITY; JOINTS];
    for (old, &joint) in original.iter_mut().zip(joints) {
        *old = frames.local(joint).map_or(Quat::IDENTITY, |tf| tf.rotation);
    }
    tally.legs += leg_ik::solve_legs(bones, ik, shared.sockets, frames);
    let sockets = shared.sockets.get(rider_entity).ok();
    let around = arm_clearance::Surroundings {
        body_id: body_asset.map_or("human_base", |a| a.id.as_str()),
        mount: mount_volumes(&ik, frames),
        fit: metrics.map_or(Vec3::ONE, |body| {
            let across = body.scale * body.girth;
            Vec3::new(across, body.scale, across)
        }),
    };
    if ik.pose_weight > 0.0 && posed_weapon.is_some() {
        stance::apply(bones, profile.stance, ik.pose_weight, aim, frames);
    }
    let mut weapon_world = None;
    let mut free = None;
    let record_placed = |ik: &mut RiderIkState, weapon: Entity, placed: weapon_pose::Placed| {
        ik.adjusted_weapon = Some(weapon);
        ik.report.weapon_depth = placed.depth;
        ik.report.placement_valid = placed.valid;
        ik.report.primary_short = placed.primary.short;
        ik.report.primary_strain = placed.primary.strain;
        ik.report.primary_phase = placed.free.map_or(ContactPhase::Supporting, |f| f.phase);
        ik.report.primary_miss = placed.free.map_or(0.0, |f| f.miss);
        ik.report.primary_contact = placed.free.map_or(1.0, |f| f.contact);
        let w = placed.primary.wrist;
        ik.report.wrists[0] = [w.flexion, w.radial, w.twist];
        (placed.world, placed.free)
    };
    if let (Some((weapon, _)), Some(stroke), Some(body)) = (posed_weapon, pose, sockets)
        && (ik.pose_weight >= 0.999 || rest_mode.is_none() || ik.carry_weight <= 0.0)
    {
        // Case A: full weapon-led pose (or a weapon with no rest mode for this posture).
        let holder = weapon_pose::Holder {
            bones,
            sockets: body,
            around,
            aim,
            eye,
            step: arm::CHOICE_RATE * dt,
        };
        let held = weapon_pose::Held {
            entity: weapon,
            sockets: shared.sockets.get(weapon).ok(),
            asset_id: shared.instances.get(weapon).map_or("", |a| a.id.as_str()),
            carry: Transform::IDENTITY,
        };
        let weight = if rest_mode.is_some() {
            ik.carry_weight
        } else {
            ik.pose_weight
        };
        let ik_ref = &mut *ik;
        if let Some(placed) = weapon_pose::apply(
            &holder,
            &held,
            profile,
            stroke,
            weight,
            &mut ik_ref.last_valid,
            &mut ik_ref.primary_arm,
            frames,
        ) {
            let (w, f) = record_placed(ik, weapon, placed);
            weapon_world = Some(w);
            free = f;
        }
    } else if let (Some(mode), Some(weapon), Some(body)) = (rest_mode, rest_weapon, sockets) {
        let carrier = rest_carry::Carrier {
            bones,
            body,
            weapon,
            weapon_sockets: shared.sockets.get(weapon).ok(),
            weapon_asset: shared.instances.get(weapon).map_or("", |a| a.id.as_str()),
            around,
        };
        let motion = rest_carry::Motion {
            gait: ik.gait,
            breath: living.map_or(0.0, |l| l.breath()),
            clock: ik.clock,
        };
        if ik.pose_weight <= 0.001 || posed_weapon.is_none() {
            // Case B: steady rest carry.
            let weight = ik.carry_weight;
            let ik_ref = &mut *ik;
            if let Some(carried) = rest_carry::apply(
                &carrier,
                profile,
                mode,
                motion,
                weight,
                &mut ik_ref.primary_arm,
                &mut ik_ref.rest,
                dt,
                frames,
            ) {
                ik.adjusted_weapon = Some(weapon);
                ik.report.rest_miss = carried.miss;
                ik.report.rest_turn = carried.turn;
                weapon_world = Some(carried.world);
            }
        } else if let Some(stroke) = pose {
            // Case C: smooth unified blend between rest carry and stroke pose without
            // releasing the carrying arm to the unposed clip mid-transition.
            let step = 0.12 * dt;
            let shift = {
                let s = &mut ik.rest.shift;
                *s -= s.clamp_length_max(step);
                *s
            };
            let rest_plan = rest_carry::plan(&carrier, profile, mode, motion, shift, frames);
            let holder = weapon_pose::Holder {
                bones,
                sockets: body,
                around,
                aim,
                eye,
                step: arm::CHOICE_RATE * dt,
            };
            let held = weapon_pose::Held {
                entity: weapon,
                sockets: shared.sockets.get(weapon).ok(),
                asset_id: shared.instances.get(weapon).map_or("", |a| a.id.as_str()),
                carry: Transform::IDENTITY,
            };
            let stroke_plan =
                weapon_pose::plan(&holder, &held, profile, stroke, &mut ik.last_valid, frames);
            if let (Some(r_plan), Some(s_plan)) = (rest_plan, stroke_plan) {
                let w = ik.pose_weight;
                let bow = 4.0 * w * (1.0 - w);
                let chest = weapon_pose::chest_frame(bones, frames).unwrap_or(r_plan.frame);
                let bow_offset = if ik.seated() && profile.primary == Side::Left {
                    chest * Vec3::new(0.08, 0.07, 0.05) * bow
                } else if mode.support == RestSupport::Weapon {
                    chest * Vec3::new(0.0, 0.02, 0.05) * bow
                } else {
                    chest * Vec3::new(-0.04, 0.02, 0.04) * bow
                };
                let mut palm = r_plan.palm.lerp(s_plan.palm, w) + bow_offset;
                let rotation = r_plan.rotation.slerp(s_plan.rotation, w).normalize();
                let place = |p: Vec3| {
                    GlobalTransform::from(
                        Transform::from_translation(
                            p - rotation * s_plan.palm_in_weapon.translation,
                        )
                        .with_rotation(rotation),
                    )
                };
                palm += rest_carry::clear_weapon(
                    &carrier,
                    &place(palm),
                    rest_carry::TRANSITION_PUSH_MAX,
                    frames,
                );
                let primary_bones = weapon_pose::arm(bones, profile.primary);
                if let Some(shoulder) = frames.world(primary_bones.upper) {
                    let body_palm_len = weapon_pose::body_palm(body, &primary_bones, frames)
                        .map_or(0.0, |p| p.translation.length());
                    let reach = anatomy::reach(primary_bones.upper_len, primary_bones.lower_len)
                        + body_palm_len;
                    palm += weapon_pose::pull_within(shoulder.translation(), palm, reach);
                }
                let pole = r_plan.pole.lerp(s_plan.pole, w).normalize_or(s_plan.pole);
                let blended_world = place(palm);
                weapon_pose::rest_cheek(
                    bones,
                    &around,
                    profile,
                    &blended_world,
                    carrier.weapon_asset,
                    ((w - 0.4) / 0.6).clamp(0.0, 1.0),
                    frames,
                );
                if s_plan.hold < 1.0 {
                    let rest_palm = Transform::from_translation(r_plan.palm)
                        .with_rotation(r_plan.rotation * r_plan.palm_in_weapon.rotation);
                    if let Some(placed) = weapon_pose::apply_blended_free(
                        &holder,
                        &held,
                        profile,
                        stroke,
                        &s_plan,
                        blended_world,
                        rest_palm,
                        w,
                        ik.carry_weight,
                        &mut ik.primary_arm,
                        frames,
                    ) {
                        let (world, f) = record_placed(ik, weapon, placed);
                        weapon_world = Some(world);
                        free = f;
                    }
                } else {
                    let blended_plan = rest_carry::Plan {
                        palm,
                        rotation,
                        palm_in_weapon: s_plan.palm_in_weapon,
                        pole,
                        frame: r_plan.frame,
                    };
                    let carry_weight = ik.carry_weight;
                    if let Some((carried, reached)) = rest_carry::solve_plan(
                        &carrier,
                        profile,
                        &blended_plan,
                        carry_weight,
                        Transform::IDENTITY,
                        &mut ik.primary_arm,
                        None,
                        dt,
                        frames,
                    ) {
                        ik.adjusted_weapon = Some(weapon);
                        ik.report.weapon_depth = s_plan.depth;
                        ik.report.placement_valid = s_plan.valid;
                        ik.report.primary_short = reached.short;
                        ik.report.primary_strain = reached.strain;
                        ik.report.primary_phase = ContactPhase::Supporting;
                        ik.report.primary_miss = 0.0;
                        ik.report.primary_contact = 1.0;
                        let wr = reached.wrist;
                        ik.report.wrists[0] = [wr.flexion, wr.radial, wr.twist];
                        ik.report.rest_miss = carried.miss;
                        ik.report.rest_turn = carried.turn;
                        weapon_world = Some(carried.world);
                    }
                }
            }
        }
    }
    let support = hand_ik::solve_offhand(
        bones,
        sockets,
        &around,
        ik,
        profile,
        weapon_world,
        arm::CHOICE_RATE * dt,
        shared.sockets,
        frames,
    );
    tally.hands += support.chains;
    ik.debug_grip_l = support.goal;
    ik.report.support_phase = support.phase;
    ik.report.support_miss = support.miss;
    ik.report.support_contact = support.contact;
    if let Some(arm) = support.arm {
        ik.report.support_short = arm.short;
        ik.report.support_strain = arm.strain;
        ik.report.wrists[1] = [arm.wrist.flexion, arm.wrist.radial, arm.wrist.twist];
    }
    if ik.lod == AnimLodTier::Local
        && ik.offhand_target == OffhandTarget::WeaponForend
        && let (Some(goal), Some(reached)) = (support.goal, support.reached)
    {
        tally.palm_error_mm = Some(1000.0 * reached.distance(goal));
    }
    ik.hand_goal = hand_goals(&ik, profile, free.as_ref(), &support);
    let mut changes = [Quat::IDENTITY; JOINTS];
    for (i, &joint) in joints.iter().enumerate() {
        if let Some(tf) = frames.local_mut(joint) {
            changes[i] = (tf.rotation * original[i].inverse()).normalize();
            tf.rotation = original[i].slerp(tf.rotation, ik.detail);
        }
    }
    ik.cached_changes = Some(changes);
    ik.cached_pose_weapon = posed_weapon;
}

/// The mount's torso and neck capsules in world space while the rider sits on it.
fn mount_volumes(ik: &RiderIkState, frames: &mut BoneFrames) -> [Option<volumes::Capsule>; 2] {
    let (Some(saddle), Some(profile)) = (ik.saddle_entity, ik.profile) else {
        return [None, None];
    };
    let Some(frame) = frames.world(saddle) else {
        return [None, None];
    };
    let scale = frame.scale().x.abs().max(0.1);
    let capsule = |a: Vec3, b: Vec3, r: f32| volumes::Capsule {
        a: frame.transform_point(a),
        b: frame.transform_point(b),
        r: r * scale,
    };
    let (torso_a, torso_b, torso_r) = profile.upper_torso_capsule();
    [
        Some(capsule(torso_a, torso_b, torso_r)),
        Some(capsule(
            profile.neck_capsule_a,
            profile.neck_capsule_b,
            profile.neck_capsule_radius,
        )),
    ]
}
