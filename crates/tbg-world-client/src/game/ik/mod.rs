//! Analytical two-bone leg IK (stirrups) and weapon-led hand IK: the carrying hand on the
//! weapon's primary palm, the support hand on its profile's keys (`MOTION03`, `MOTION06`,
//! `MOTION12`, ART-015).

mod hand_ik;
mod weapon_pose;
pub(in crate::game) use weapon_pose::WeaponStroke;
mod bone_frames;
mod clearance;
mod leg_ik;
mod math;
pub(in crate::game) use bone_frames::{BoneFrames, apply_writes};
pub(in crate::game) use math::solve_two_bone_positions;

#[cfg(test)]
mod tests;

use bevy::{prelude::*, utils::Parallel};

use super::{
    mount_profile::MountProfile,
    presentation::{
        self,
        hands::HandPose,
        profile::{Profile, Side},
    },
    secondary_motion::AnimLodTier,
};
use crate::assets::{AimBones, ResolvedSockets};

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
    adjusted_weapon: Option<Entity>,
    /// Target leg IK weight (1.0 when seated, 0.0 when dismounting/on foot).
    pub leg_target_weight: f32,
    pub leg_weight: f32,
    pub right_leg_factor: f32,
    cached_changes: Option<[Quat; JOINTS]>,
    /// Weight of the weapon-led arm pose and the stroke it fades out with.
    pose_weight: f32,
    last_stroke: Option<WeaponStroke>,
    /// Shoulder-to-eye placement blend of the carrying palm across view switches.
    sight: weapon_pose::SightBlend,
    /// The socket-driven weapon whose arm deltas the cache holds.
    cached_pose_weapon: Option<(Entity, u8)>,
    detail: f32,
    /// Active off-hand target mode (`WeaponForend` vs `SaddleHorn`).
    pub offhand_target: OffhandTarget,
    /// Weapon id and normalized authoritative reload stroke.
    pub reload: Option<(u8, f32)>,
    /// Target off-hand IK weight.
    pub offhand_target_weight: f32,
    pub offhand_weight: f32,
    /// Mount family profile supplying torso exclusion capsule and knee pole hints.
    pub profile: Option<MountProfile>,
    /// Hand pose each hand should take this frame (left, right); `None` keeps the clip's fingers.
    pub hand_goal: [Option<HandPose>; 2],
    /// Last resolved world positions for F8 diagnostic gizmos.
    pub debug_stirrup_l: Option<Vec3>,
    pub debug_stirrup_r: Option<Vec3>,
    pub debug_grip_l: Option<Vec3>,
}

/// Legs, then the left and right arm chains with their wrists.
const JOINTS: usize = 10;
/// Without a socket-driven weapon the right arm stays the clip's.
const UNPOSED_JOINTS: usize = 7;

fn chain(bones: &AimBones) -> [Entity; JOINTS] {
    [
        bones.thigh_l,
        bones.shin_l,
        bones.thigh_r,
        bones.shin_r,
        bones.upperarm_l,
        bones.forearm_l,
        bones.hand_l,
        bones.upperarm_r,
        bones.forearm_r,
        bones.hand_r,
    ]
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
    support: &hand_ik::Support,
) -> [Option<HandPose>; 2] {
    let mut goals = [None, None];
    if ik.weapon_entity.is_some() && !ik.stowed {
        let grip = match ik.stroke {
            Some(WeaponStroke::Release(t)) if t < 0.12 => profile.grip_fire,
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
struct Shared<'a, 'w, 's, 'd> {
    dt: f32,
    blend: f32,
    frame: u64,
    look: Option<&'a crate::game::camera_mode::Look>,
    sockets: &'a Query<'w, 's, &'d ResolvedSockets>,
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
    )>,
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
    };
    riders.par_iter_mut().for_each_init(
        || {
            (
                tallies.borrow_local_mut(),
                BoneFrames::new(&parents, &transforms),
            )
        },
        |(tally, frames), (rider_entity, bones, mut ik, aim)| {
            solve_rider(&shared, rider_entity, bones, &mut ik, aim, tally, frames);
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

/// One rider's leg, weapon and support-hand solve, written into `frames`.
fn solve_rider(
    shared: &Shared,
    rider_entity: Entity,
    bones: &AimBones,
    ik: &mut RiderIkState,
    aim: &crate::game::riders::AimTracker,
    tally: &mut Tally,
    frames: &mut BoneFrames,
) {
    let (dt, blend) = (shared.dt, shared.blend);
    tally.lod[ik.lod as usize] += 1;
    ik.leg_weight += (ik.leg_target_weight - ik.leg_weight) * blend;
    ik.offhand_weight += (ik.offhand_target_weight - ik.offhand_weight) * blend;
    ik.debug_stirrup_l = None;
    ik.debug_stirrup_r = None;
    ik.debug_grip_l = None;

    let joints = chain(bones);
    let profile = presentation::profile::for_weapon(ik.weapon_id);
    let eye = shared
        .look
        .filter(|v| v.first && v.human == Some(rider_entity));
    let live = ik
        .stroke
        .filter(|_| !ik.stowed && (eye.is_some() || profile.third_person_pose));
    // The weapon-led arm fades in and out instead of popping on aim start, stop or a view
    // switch; while fading out it keeps the last stroke it had.
    let goal = if live.is_some() { 1.0 } else { 0.0 };
    ik.pose_weight += (goal - ik.pose_weight) * (1.0 - (-dt * 16.0).exp());
    if live.is_some() {
        ik.last_stroke = live;
    } else if ik.pose_weight < 0.02 || ik.stowed {
        ik.last_stroke = None;
        ik.pose_weight = 0.0;
    }
    ik.sight.step(eye.is_some(), dt);
    let pose = live.or(ik.last_stroke);
    let posed_weapon = ik
        .weapon_entity
        .zip(pose)
        .map(|(weapon, _)| (weapon, ik.weapon_id));
    if posed_weapon != ik.cached_pose_weapon {
        ik.cached_pose_weapon = None;
    }
    if let Some(adjusted) = ik.adjusted_weapon
        && Some(adjusted) != posed_weapon.map(|(entity, _)| entity)
    {
        if !ik.stowed
            && Some(adjusted) == ik.weapon_entity
            && let Some(transform) = frames.local_mut(adjusted)
        {
            *transform = Transform::IDENTITY;
        }
        ik.adjusted_weapon = None;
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
    let mut weapon_world = None;
    if let (Some((weapon, _)), Some(stroke), Some(sockets)) = (posed_weapon, pose, sockets) {
        weapon_world = weapon_pose::apply(
            bones,
            sockets,
            weapon,
            shared.sockets.get(weapon).ok(),
            profile,
            stroke,
            ik.pose_weight,
            eye,
            &mut ik.sight,
            aim,
            frames,
        );
        if weapon_world.is_some() {
            ik.adjusted_weapon = Some(weapon);
        }
    }
    let support = hand_ik::solve_offhand(
        bones,
        sockets,
        ik,
        profile,
        weapon_world,
        shared.sockets,
        frames,
    );
    tally.hands += support.chains;
    ik.debug_grip_l = support.goal;
    if ik.lod == AnimLodTier::Local
        && ik.offhand_target == OffhandTarget::WeaponForend
        && let (Some(goal), Some(reached)) = (support.goal, support.reached)
    {
        tally.palm_error_mm = Some(1000.0 * reached.distance(goal));
    }
    ik.hand_goal = hand_goals(ik, profile, &support);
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
