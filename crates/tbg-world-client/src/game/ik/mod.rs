//! Analytical Two-Bone Leg IK (stirrups) & Off-Hand Weapon IK (foregrip)
//! (`MOTION03`, `MOTION06`, `MOTION12`).

mod hand_ik;
mod weapon_pose;
pub(in crate::game) use weapon_pose::WeaponStroke;
mod clearance;
mod leg_ik;
mod math;
pub(in crate::game) use math::{compose_to_world, solve_two_bone_positions};

#[cfg(test)]
mod tests;

use bevy::prelude::*;

use super::{mount_profile::MountProfile, secondary_motion::AnimLodTier};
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

/// Which socket target drives the rider's left off-hand two-bone IK.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::game) enum OffhandTarget {
    #[default]
    None,
    /// Aim/Shoot: cradle underneath weapon's `socket_grip_left`.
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
    /// Rendered active weapon entity whose `ResolvedSockets` provide live `grip_left`.
    pub weapon_entity: Option<Entity>,
    pub weapon_id: u8,
    pub stroke: Option<WeaponStroke>,
    pub stowed: bool,
    adjusted_weapon: Option<Entity>,
    /// Target leg IK weight (1.0 when seated, 0.0 when dismounting/on foot).
    pub leg_target_weight: f32,
    pub leg_weight: f32,
    pub right_leg_factor: f32,
    cached_changes: Option<[Quat; 8]>,
    cached_right_weapon: Option<(Entity, u8)>,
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
    /// Last resolved world positions for F8 diagnostic gizmos.
    pub debug_stirrup_l: Option<Vec3>,
    pub debug_stirrup_r: Option<Vec3>,
    pub debug_grip_l: Option<Vec3>,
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
    )>,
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

    for (rider_entity, bones, mut ik, aim) in &mut riders {
        match ik.lod {
            AnimLodTier::Local => perf.lod_local += 1,
            AnimLodTier::Near => perf.lod_near += 1,
            AnimLodTier::Mid => perf.lod_mid += 1,
            AnimLodTier::Far => perf.lod_far += 1,
        }
        ik.leg_weight += (ik.leg_target_weight - ik.leg_weight) * blend;
        ik.offhand_weight += (ik.offhand_target_weight - ik.offhand_weight) * blend;
        ik.debug_stirrup_l = None;
        ik.debug_stirrup_r = None;
        ik.debug_grip_l = None;

        let joints = [
            bones.thigh_l,
            bones.shin_l,
            bones.thigh_r,
            bones.shin_r,
            bones.upperarm_l,
            bones.forearm_l,
            bones.upperarm_r,
            bones.forearm_r,
        ];
        let eye = look
            .as_deref()
            .filter(|v| v.first && v.human == Some(rider_entity));
        let pose = ik
            .stroke
            .filter(|_| !ik.stowed && (eye.is_some() || matches!(ik.weapon_id, 3..=5)));
        let right_weapon = ik
            .weapon_entity
            .zip(pose)
            .map(|(weapon, _)| (weapon, ik.weapon_id));
        if right_weapon != ik.cached_right_weapon {
            ik.cached_right_weapon = None;
        }
        if let Some(adjusted) = ik.adjusted_weapon
            && Some(adjusted) != right_weapon.map(|(entity, _)| entity)
        {
            if !ik.stowed
                && Some(adjusted) == ik.weapon_entity
                && let Ok(mut transform) = transforms.get_mut(adjusted)
            {
                *transform = Transform::IDENTITY;
            }
            ik.adjusted_weapon = None;
        }
        let goal = if ik.lod == AnimLodTier::Far { 0.0 } else { 1.0 };
        ik.detail += (goal - ik.detail) * blend;
        if !ik.lod.run_procedural(*frame_counter) || ik.detail < 0.002 {
            if let Some(cache) = ik.cached_changes
                && ik.detail >= 0.002
            {
                let count = if ik.cached_right_weapon.is_some() {
                    8
                } else {
                    6
                };
                for (&joint, delta) in joints[..count].iter().zip(cache) {
                    if let Ok(mut tf) = transforms.get_mut(joint) {
                        tf.rotation =
                            (Quat::IDENTITY.slerp(delta, ik.detail) * tf.rotation).normalize();
                    }
                }
            }
            continue;
        }
        // Original slots are authored in the clip. Only an active socket-driven stroke owns the right arm.
        let count = if right_weapon.is_some() { 8 } else { 6 };
        let joints = &joints[..count];
        let mut original = [Quat::IDENTITY; 8];
        for (old, &joint) in original.iter_mut().zip(joints) {
            *old = transforms
                .get(joint)
                .map_or(Quat::IDENTITY, |tf| tf.rotation);
        }
        perf.active_leg_ik +=
            leg_ik::solve_legs(bones, &mut ik, &sockets_q, &parents, &mut transforms);
        let sockets = sockets_q.get(rider_entity).ok();
        if let (Some((weapon, slot)), Some(stroke), Some(sockets)) = (right_weapon, pose, sockets)
            && weapon_pose::apply(
                bones,
                sockets,
                weapon,
                slot,
                stroke,
                eye,
                aim,
                &parents,
                &mut transforms,
            )
        {
            ik.adjusted_weapon = Some(weapon);
        }
        let palm = sockets
            .and_then(|sockets| sockets.entities.get("grip_left").copied())
            .unwrap_or(bones.hand_l);
        perf.active_hand_ik +=
            hand_ik::solve_offhand(bones, palm, &mut ik, &sockets_q, &parents, &mut transforms);
        if ik.lod == AnimLodTier::Local
            && ik.offhand_target == OffhandTarget::WeaponForend
            && let Some(goal) = ik.debug_grip_l
            && let Some(reached) = math::compose_to_world(palm, &parents, &transforms)
        {
            perf.local_palm_error_mm = Some(1000.0 * reached.translation().distance(goal));
        }
        let mut changes = [Quat::IDENTITY; 8];
        for (i, &joint) in joints.iter().enumerate() {
            if let Ok(mut tf) = transforms.get_mut(joint) {
                changes[i] = (tf.rotation * original[i].inverse()).normalize();
                tf.rotation = original[i].slerp(tf.rotation, ik.detail);
            }
        }
        ik.cached_changes = Some(changes);
        ik.cached_right_weapon = right_weapon;
    }

    perf.ik_us = start.elapsed().as_micros() as u32;
}
