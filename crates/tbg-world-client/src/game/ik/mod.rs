//! Analytical two-bone leg IK (stirrups) and the weapon contact chain (ART-015 V2, `MOTION03`,
//! `MOTION06`, `MOTION12`): stance → weapon placement with body clearance and reach → primary
//! arm (the weapon follows its palm) → support arm on its profile's keys → hand poses.

mod anatomy;
mod arm;
mod hand_ik;
mod rest_carry;
mod stance;
mod weapon_pose;
pub(in crate::game) use hand_ik::ContactPhase;
pub(in crate::game) use weapon_pose::WeaponStroke;
mod clearance;
mod leg_ik;
mod math;
pub(in crate::game) mod volumes;
pub(in crate::game) use math::{compose_to_world, solve_two_bone_positions};

#[cfg(test)]
mod tests;

use bevy::prelude::*;

use super::{
    mount_profile::MountProfile,
    presentation::{
        self,
        hands::HandPose,
        profile::{Profile, Side},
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
    /// The last placement the settle could solve, shown while a frame cannot be.
    last_valid: weapon_pose::LastValid,
    /// The support arm's last roll and swivel, so its elbow moves continuously.
    support_arm: arm::ArmMemory,
    /// The support palm's way between the weapon and the saddle horn.
    handover: hand_ik::Handover,
    /// Weight of the unused weapon's mounted rest carry (`rest_carry`).
    rest_weight: f32,
    /// The carrying arm's last roll and swivel in the rest carry.
    rest_arm: arm::ArmMemory,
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

    /// How far the unused weapon's mounted rest carry is in (1) or out (0).
    pub(in crate::game) fn rest_weight(&self) -> f32 {
        self.rest_weight
    }

    /// Eases the rest carry in while a rider holds a weapon with one and does not use it, out
    /// while it does or turns far; a weapon on the back takes it out at once.
    fn ease_rest(&mut self, profile: &Profile, blend: f32) {
        if self.stowed || profile.rest.is_none() {
            self.rest_weight = 0.0;
            return;
        }
        let resting = self.saddle_entity.is_some()
            && self.weapon_entity.is_some()
            && self.stroke.is_none()
            && self.lod != AnimLodTier::Far;
        let goal = if resting { 1.0 } else { 0.0 };
        self.rest_weight += (goal - self.rest_weight) * blend;
        if self.rest_weight < rest_carry::REST_MIN {
            self.rest_weight = 0.0;
        }
    }
}

/// Legs, the left and right arm chains with their wrists, then the spine, neck and head the
/// stance turns.
const JOINTS: usize = 15;
/// Without a socket-driven weapon only the legs and the arms at rest move off the clip: the hand
/// on the saddle horn (the right one beside a bow) and the arm carrying a weapon's rest carry.
const UNPOSED_JOINTS: usize = 10;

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
        bones.spine_01,
        bones.spine_02,
        bones.spine_03,
        bones.neck,
        bones.head,
    ]
}

/// The right arm's joints in `chain`.
const RIGHT_ARM: std::ops::Range<usize> = 7..10;

/// The arms (left, right) a rider at rest moves off the clip: the hand on the saddle horn and the
/// arm carrying a rest carry.
fn resting_arms(ik: &RiderIkState, profile: &Profile) -> [bool; 2] {
    let mut arms = [false; 2];
    if ik.offhand_target == OffhandTarget::SaddleHorn && ik.offhand_weight > 0.02 {
        arms[side_index(hand_ik::rest_side(ik, profile))] = true;
    }
    if ik.rest_weight > 0.0 {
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

/// Runs in `PostUpdate` after `aim_upper_body` and before `TransformSystems::Propagate`.
#[allow(clippy::too_many_arguments)]
pub(super) fn solve_rider_ik(
    time: Res<Time>,
    look: Option<Res<crate::game::camera_mode::Look>>,
    mut frame_counter: Local<u64>,
    mut perf: ResMut<MotionPerfStats>,
    mut riders: Query<(
        Entity,
        &AimBones,
        &mut RiderIkState,
        &crate::game::riders::AimTracker,
        Option<&AssetInstance>,
    )>,
    instances: Query<&AssetInstance>,
    sockets_q: Query<&ResolvedSockets>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let start = web_time::Instant::now();
    *frame_counter = frame_counter.wrapping_add(1);
    let dt = time.delta_secs().min(1.0 / 30.0);
    let blend = 1.0 - (-dt * 14.0).exp();

    perf.lod_local = 0;
    perf.lod_near = 0;
    perf.lod_mid = 0;
    perf.lod_far = 0;
    perf.active_leg_ik = 0;
    perf.active_hand_ik = 0;
    perf.local_palm_error_mm = None;

    for (rider_entity, bones, mut ik, aim, body_asset) in &mut riders {
        match ik.lod {
            AnimLodTier::Local => perf.lod_local += 1,
            AnimLodTier::Near => perf.lod_near += 1,
            AnimLodTier::Mid => perf.lod_mid += 1,
            AnimLodTier::Far => perf.lod_far += 1,
        }
        ik.leg_weight += (ik.leg_target_weight - ik.leg_weight) * blend;
        ik.offhand_weight += (ik.offhand_target_weight - ik.offhand_weight) * blend;
        ik.handover.tick(dt);
        ik.debug_stirrup_l = None;
        ik.debug_stirrup_r = None;
        ik.debug_grip_l = None;
        ik.debug_support_pole = None;

        let joints = chain(bones);
        let profile = presentation::profile::for_weapon(ik.weapon_id);
        ik.ease_rest(profile, blend);
        let eye = look
            .as_deref()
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
        let rest_weapon = ik.weapon_entity.filter(|_| ik.rest_weight > 0.0);
        let carried = posed_weapon.map(|(entity, _)| entity).or(rest_weapon);
        if let Some(adjusted) = ik.adjusted_weapon
            && Some(adjusted) != carried
        {
            if !ik.stowed
                && Some(adjusted) == ik.weapon_entity
                && let Ok(mut transform) = transforms.get_mut(adjusted)
            {
                *transform = Transform::IDENTITY;
            }
            ik.adjusted_weapon = None;
            // Another weapon (or none) brings other elbow poles: the arms choose afresh.
            ik.last_valid.primary_arm = arm::ArmMemory::default();
            ik.support_arm = arm::ArmMemory::default();
            ik.rest_arm = arm::ArmMemory::default();
        }
        let goal = if ik.lod == AnimLodTier::Far { 0.0 } else { 1.0 };
        ik.detail += (goal - ik.detail) * blend;
        if !ik.lod.run_procedural(*frame_counter) || ik.detail < 0.002 {
            if let Some(cache) = ik.cached_changes
                && ik.detail >= 0.002
            {
                let count = if ik.cached_pose_weapon.is_some() {
                    JOINTS
                } else {
                    UNPOSED_JOINTS
                };
                for (&joint, delta) in joints[..count].iter().zip(cache) {
                    if let Ok(mut tf) = transforms.get_mut(joint) {
                        tf.rotation =
                            (Quat::IDENTITY.slerp(delta, ik.detail) * tf.rotation).normalize();
                    }
                }
            }
            if ik.detail < 0.002 {
                ik.hand_goal = [None, None];
            }
            continue;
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
            *old = transforms
                .get(joint)
                .map_or(Quat::IDENTITY, |tf| tf.rotation);
        }
        perf.active_leg_ik +=
            leg_ik::solve_legs(bones, &mut ik, &sockets_q, &parents, &mut transforms);
        let sockets = sockets_q.get(rider_entity).ok();
        let mut carry = Transform::IDENTITY;
        if let (Some(rest), Some(weapon), Some(body)) =
            (profile.rest.as_ref(), rest_weapon, sockets)
        {
            let carrier = rest_carry::Carrier {
                bones,
                body,
                weapon,
                weapon_sockets: sockets_q.get(weapon).ok(),
            };
            let weight = ik.rest_weight;
            if let Some(local) = rest_carry::apply(
                &carrier,
                profile,
                rest,
                weight,
                &mut ik.rest_arm,
                arm::CHOICE_RATE * dt,
                &parents,
                &mut transforms,
            ) {
                carry = local;
                ik.adjusted_weapon = Some(weapon);
            }
        }
        let mut weapon_world = None;
        let mut free = None;
        if let (Some((weapon, _)), Some(stroke), Some(sockets)) = (posed_weapon, pose, sockets) {
            stance::apply(
                bones,
                profile.stance,
                ik.pose_weight,
                aim,
                &parents,
                &mut transforms,
            );
            let mount = mount_volume(&ik, &parents, &transforms);
            let holder = weapon_pose::Holder {
                bones,
                sockets,
                body_id: body_asset.map_or("human_base", |a| a.id.as_str()),
                mount,
                aim,
                eye,
                step: arm::CHOICE_RATE * dt,
            };
            let held = weapon_pose::Held {
                entity: weapon,
                sockets: sockets_q.get(weapon).ok(),
                asset_id: instances.get(weapon).map_or("", |a| a.id.as_str()),
                carry,
            };
            let weight = ik.pose_weight;
            let placed = weapon_pose::apply(
                &holder,
                &held,
                profile,
                stroke,
                weight,
                &mut ik.last_valid,
                &parents,
                &mut transforms,
            );
            if let Some(placed) = placed {
                ik.adjusted_weapon = Some(weapon);
                weapon_world = Some(placed.world);
                ik.report.weapon_depth = placed.depth;
                ik.report.placement_valid = placed.valid;
                ik.report.primary_short = placed.primary.short;
                ik.report.primary_strain = placed.primary.strain;
                free = placed.free;
                ik.report.primary_phase = free.map_or(ContactPhase::Supporting, |f| f.phase);
                ik.report.primary_miss = free.map_or(0.0, |f| f.miss);
                ik.report.primary_contact = free.map_or(1.0, |f| f.contact);
                let w = placed.primary.wrist;
                ik.report.wrists[0] = [w.flexion, w.radial, w.twist];
            }
        }
        let support = hand_ik::solve_offhand(
            bones,
            sockets,
            &mut ik,
            profile,
            weapon_world,
            arm::CHOICE_RATE * dt,
            &sockets_q,
            &parents,
            &mut transforms,
        );
        perf.active_hand_ik += support.chains;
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
            perf.local_palm_error_mm = Some(1000.0 * reached.distance(goal));
        }
        ik.hand_goal = hand_goals(&ik, profile, free.as_ref(), &support);
        let mut changes = [Quat::IDENTITY; JOINTS];
        for (i, &joint) in joints.iter().enumerate() {
            if let Ok(mut tf) = transforms.get_mut(joint) {
                changes[i] = (tf.rotation * original[i].inverse()).normalize();
                tf.rotation = original[i].slerp(tf.rotation, ik.detail);
            }
        }
        ik.cached_changes = Some(changes);
        ik.cached_pose_weapon = posed_weapon;
    }

    perf.ik_us = start.elapsed().as_micros() as u32;
}

/// The mount's torso capsule in world space while the rider sits on it.
fn mount_volume(
    ik: &RiderIkState,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<volumes::Capsule> {
    let (saddle, profile) = (ik.saddle_entity?, ik.profile?);
    let frame = compose_to_world(saddle, parents, transforms)?;
    Some(volumes::Capsule {
        a: frame.transform_point(profile.torso_capsule_a),
        b: frame.transform_point(profile.torso_capsule_b),
        r: profile.torso_capsule_radius * frame.scale().x.abs().max(0.1),
    })
}
