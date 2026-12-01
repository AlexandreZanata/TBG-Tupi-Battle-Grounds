//! Analytical Two-Bone Leg IK (stirrups) & Off-Hand Weapon IK (foregrip) (MOTION03, MOTION06, MOTION12).
//!
//! Runs strictly in `PostUpdate` AFTER `AnimationSystems`, `secondary_motion`, and
//! `aim_upper_body`, and BEFORE `TransformSystems::Propagate`:
//! - **Leg IK**: Solves `thigh -> shin -> foot` in rider-root space against live
//!   `socket_stirrup_left` and `socket_stirrup_right` transforms on the rendered saddle,
//!   pushing knees outward past the mount's torso exclusion capsule and clamping reach
//!   to 98.5% of anatomical limb length so legs never pop or clip the dinosaur barrel.
//! - **Off-Hand Weapon IK**: Solves `upperarm_l -> forearm_l -> hand_l` against the
//!   equipped weapon's live `socket_grip_left` during Aim and Shoot, smoothly blending
//!   to 0 during Reload or relaxed riding (zero dependency cycle: right hand drives
//!   weapon, left arm reaches to it!).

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
}

/// Per-rider IK inputs updated each frame by `riders::pose`.
#[derive(Component, Default, Clone, Copy, Debug)]
pub(super) struct RiderIkState {
    pub lod: AnimLodTier,
    /// Rendered saddle entity whose `ResolvedSockets` provide live stirrup coordinates.
    pub saddle_entity: Option<Entity>,
    /// Rendered active weapon entity whose `ResolvedSockets` provide live `grip_left`.
    pub weapon_entity: Option<Entity>,
    /// Target leg IK weight (1.0 when seated, 0.0 when dismounting/on foot).
    pub leg_target_weight: f32,
    pub leg_weight: f32,
    /// Target off-hand weapon IK weight (1.0 when aiming/shooting, 0.0 when reloading/relaxed).
    pub offhand_target_weight: f32,
    pub offhand_weight: f32,
    /// Mount family profile supplying torso exclusion capsule and knee pole hints.
    pub profile: Option<MountProfile>,
    /// Last resolved world positions for F8 diagnostic gizmos.
    pub debug_stirrup_l: Option<Vec3>,
    pub debug_stirrup_r: Option<Vec3>,
    pub debug_grip_l: Option<Vec3>,
}

/// Pure analytical two-bone IK solver in a common coordinate space.
///
/// Returns `(upper_world_dir, lower_world_dir, joint_pos)` where `joint_pos` is
/// the solved knee/elbow position, guaranteed to satisfy anatomical reach clamping
/// (`<= 0.985 * (l1 + l2)`) and bend cleanly along `pole_dir`.
pub(super) fn solve_two_bone_positions(
    root: Vec3,
    target: Vec3,
    pole_hint: Vec3,
    l1: f32,
    l2: f32,
) -> (Vec3, Vec3) {
    let to_target = target - root;
    let raw_dist = to_target.length();
    let min_dist = (l1 - l2).abs() + 0.025;
    let max_dist = (l1 + l2) * 0.985;
    let dist = raw_dist.clamp(min_dist, max_dist);
    let axis = if raw_dist > 1e-4 {
        to_target / raw_dist
    } else {
        Vec3::NEG_Y
    };
    let clamped_target = root + axis * dist;

    // Law of cosines for the angle at the root joint.
    let cos_a = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-0.999, 0.999);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();

    // Build orthonormal bend plane aligned with `pole_hint`.
    let mut bend = pole_hint - axis * pole_hint.dot(axis);
    if bend.length_squared() < 1e-6 {
        bend = axis.any_orthonormal_vector();
    } else {
        bend = bend.normalize();
    }

    let joint = root + (axis * cos_a + bend * sin_a) * l1;
    (joint, clamped_target)
}

/// Push a point strictly outside a segment capsule `(a, b, radius)` so knees never
/// penetrate the mount's dorsal barrel or ribcage (MOTION03).
pub(super) fn push_outside_capsule(
    point: Vec3,
    a: Vec3,
    b: Vec3,
    radius: f32,
    side_sign: f32,
) -> Vec3 {
    let ab = b - a;
    let ab_len_sq = ab.length_squared();
    let t = if ab_len_sq > 1e-6 {
        ((point - a).dot(ab) / ab_len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = a + ab * t;
    let delta = point - closest;
    let dist = delta.length();
    if dist >= radius {
        return point;
    }
    let outward = if dist > 1e-4 {
        delta / dist
    } else {
        Vec3::new(side_sign, 0.0, 0.2).normalize()
    };
    closest + outward * (radius + 0.012)
}

/// Compose an entity's full world transform from live `Transform` components up to
/// the topmost root (depth cap 48 covers mount -> skeleton -> seat -> rider -> weapon -> grip).
/// Needed because `GlobalTransform` has not propagated yet during pre-propagate `PostUpdate`.
fn compose_to_world(
    entity: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<GlobalTransform> {
    let mut chain = Vec::with_capacity(28);
    let mut current = entity;
    for _ in 0..48 {
        chain.push(*transforms.get(current).ok()?);
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => break,
        }
    }
    let mut acc = GlobalTransform::IDENTITY;
    for tf in chain.into_iter().rev() {
        acc = acc.mul_transform(tf);
    }
    Some(acc)
}

/// Apply analytical two-bone IK rotation directly onto `(upper_bone, lower_bone)` local transforms.
#[allow(clippy::too_many_arguments)]
fn apply_two_bone_chain(
    upper: Entity,
    lower: Entity,
    tip: Entity,
    target_world: Vec3,
    pole_world: Vec3,
    weight: f32,
    fallback_l1: f32,
    fallback_l2: f32,
    capsule_world: Option<(Vec3, Vec3, f32, f32)>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> bool {
    if weight < 0.01 {
        return false;
    }
    let (Some(upper_g), Some(lower_g), Some(tip_g)) = (
        compose_to_world(upper, parents, transforms),
        compose_to_world(lower, parents, transforms),
        compose_to_world(tip, parents, transforms),
    ) else {
        return false;
    };

    let p_root = upper_g.translation();
    let p_mid = lower_g.translation();
    let p_tip = tip_g.translation();
    let l1 = {
        let d = p_root.distance(p_mid);
        if d > 0.05 { d } else { fallback_l1 }
    };
    let l2 = {
        let d = p_mid.distance(p_tip);
        if d > 0.05 { d } else { fallback_l2 }
    };

    let mut desired_pole = pole_world;
    if let Some((cap_a, cap_b, cap_r, side_sign)) = capsule_world {
        let test_mid = p_root + (desired_pole.normalize_or(Vec3::X) * l1 * 0.5);
        let pushed = push_outside_capsule(test_mid, cap_a, cap_b, cap_r, side_sign);
        if pushed.distance_squared(test_mid) > 1e-6 {
            desired_pole = (pushed - p_root).normalize_or(desired_pole);
        }
    }

    let (mut solved_mid, solved_tip) =
        solve_two_bone_positions(p_root, target_world, desired_pole, l1, l2);

    // Post-solve torso exclusion safeguard for the knee joint itself.
    if let Some((cap_a, cap_b, cap_r, side_sign)) = capsule_world {
        let cleared = push_outside_capsule(solved_mid, cap_a, cap_b, cap_r, side_sign);
        if cleared.distance_squared(solved_mid) > 1e-6 {
            let new_pole = (cleared - p_root).normalize_or(desired_pole);
            let (re_mid, _) = solve_two_bone_positions(p_root, target_world, new_pole, l1, l2);
            solved_mid = re_mid;
        }
    }

    // Rotate upper bone so its current direction `(p_mid - p_root)` aligns with `(solved_mid - p_root)`.
    let cur_u = (p_mid - p_root).normalize_or(Vec3::NEG_Y);
    let des_u = (solved_mid - p_root).normalize_or(cur_u);
    let delta_u_world = Quat::from_rotation_arc(cur_u, des_u);
    let blended_u_world = Quat::IDENTITY.slerp(delta_u_world, weight);

    let upper_parent_rot = parents
        .get(upper)
        .ok()
        .and_then(|p| compose_to_world(p.parent(), parents, transforms))
        .map(|g| g.to_scale_rotation_translation().1)
        .unwrap_or(Quat::IDENTITY);
    let delta_u_local = upper_parent_rot.inverse() * blended_u_world * upper_parent_rot;
    if let Ok(mut tf) = transforms.get_mut(upper) {
        tf.rotation = (delta_u_local * tf.rotation).normalize();
    }

    // Re-read lower & tip world positions after upper rotation, then align lower bone to target.
    let (Some(lower_g2), Some(tip_g2)) = (
        compose_to_world(lower, parents, transforms),
        compose_to_world(tip, parents, transforms),
    ) else {
        return true;
    };
    let cur_l = (tip_g2.translation() - lower_g2.translation()).normalize_or(Vec3::NEG_Y);
    let des_l = (solved_tip - lower_g2.translation()).normalize_or(cur_l);
    let delta_l_world = Quat::from_rotation_arc(cur_l, des_l);
    let blended_l_world = Quat::IDENTITY.slerp(delta_l_world, weight);

    let lower_parent_rot = compose_to_world(upper, parents, transforms)
        .map(|g| g.to_scale_rotation_translation().1)
        .unwrap_or(Quat::IDENTITY);
    let delta_l_local = lower_parent_rot.inverse() * blended_l_world * lower_parent_rot;
    if let Ok(mut tf) = transforms.get_mut(lower) {
        tf.rotation = (delta_l_local * tf.rotation).normalize();
    }
    true
}

/// Runs in `PostUpdate` after `aim_upper_body` and before `TransformSystems::Propagate`.
#[allow(clippy::too_many_arguments)]
pub(super) fn solve_rider_ik(
    time: Res<Time>,
    mut frame_counter: Local<u64>,
    mut perf: ResMut<MotionPerfStats>,
    mut riders: Query<(Entity, &AimBones, &mut RiderIkState)>,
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

    for (_rider_entity, bones, mut ik) in &mut riders {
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

        if !ik.lod.run_procedural(*frame_counter) {
            continue;
        }

        // 1. Two-Bone Leg IK targeting the rendered saddle's live stirrup sockets!
        if ik.leg_weight > 0.02
            && let Some(saddle_entity) = ik.saddle_entity
            && let Ok(saddle_sockets) = sockets_q.get(saddle_entity)
            && let Some(profile) = ik.profile
            && let Some(saddle_g) = compose_to_world(saddle_entity, &parents, &transforms)
        {
            let (saddle_scale, saddle_rot, _) = saddle_g.to_scale_rotation_translation();
            let uniform_s = saddle_scale.x.abs().max(0.1);
            let saddle_up = saddle_rot * Vec3::Y;
            let cap_a = saddle_g.transform_point(profile.torso_capsule_a);
            let cap_b = saddle_g.transform_point(profile.torso_capsule_b);
            let cap_r = profile.torso_capsule_radius * uniform_s;
            // Ankle bone sits ~6.5 cm above boot sole so soles rest flush on the stirrup treads.
            let ankle_lift = saddle_up * 0.065;

            // Left stirrup -> left leg (`thigh_l -> shin_l -> foot_l`)
            if let Some(&stirrup_l) = saddle_sockets.entities.get("stirrup_left")
                && let Some(target_g) = compose_to_world(stirrup_l, &parents, &transforms)
            {
                let tread_pos = target_g.translation();
                ik.debug_stirrup_l = Some(tread_pos);
                let pole_l = saddle_rot * profile.knee_pole_hint;
                if apply_two_bone_chain(
                    bones.thigh_l,
                    bones.shin_l,
                    bones.foot_l,
                    tread_pos + ankle_lift,
                    pole_l,
                    ik.leg_weight,
                    bones.thigh_len,
                    bones.shin_len,
                    Some((cap_a, cap_b, cap_r, 1.0)),
                    &parents,
                    &mut transforms,
                ) {
                    perf.active_leg_ik += 1;
                }
            }

            // Right stirrup -> right leg (`thigh_r -> shin_r -> foot_r`)
            if let Some(&stirrup_r) = saddle_sockets.entities.get("stirrup_right")
                && let Some(target_g) = compose_to_world(stirrup_r, &parents, &transforms)
            {
                let tread_pos = target_g.translation();
                ik.debug_stirrup_r = Some(tread_pos);
                let pole_r = saddle_rot
                    * Vec3::new(
                        -profile.knee_pole_hint.x,
                        profile.knee_pole_hint.y,
                        profile.knee_pole_hint.z,
                    );
                if apply_two_bone_chain(
                    bones.thigh_r,
                    bones.shin_r,
                    bones.foot_r,
                    tread_pos + ankle_lift,
                    pole_r,
                    ik.leg_weight,
                    bones.thigh_len,
                    bones.shin_len,
                    Some((cap_a, cap_b, cap_r, -1.0)),
                    &parents,
                    &mut transforms,
                ) {
                    perf.active_leg_ik += 1;
                }
            }
        }

        // 2. Off-Hand Weapon IK (`upperarm_l -> forearm_l -> hand_l` -> `socket_grip_left`)!
        if ik.offhand_weight > 0.02
            && let Some(weapon_entity) = ik.weapon_entity
            && let Ok(weapon_sockets) = sockets_q.get(weapon_entity)
            && let Some(&grip_l) = weapon_sockets.entities.get("grip_left")
            && let Some(grip_g) = compose_to_world(grip_l, &parents, &transforms)
            && let Some(chest_g) = compose_to_world(bones.spine_03, &parents, &transforms)
        {
            let target_pos = grip_g.translation();
            ik.debug_grip_l = Some(target_pos);
            let (_, chest_rot, _) = chest_g.to_scale_rotation_translation();
            // Natural downward-outward elbow pole for cradling a rifle/crossbow forend.
            let elbow_pole = chest_rot * Vec3::new(0.45, -0.82, -0.35);
            if apply_two_bone_chain(
                bones.upperarm_l,
                bones.forearm_l,
                bones.hand_l,
                target_pos,
                elbow_pole,
                ik.offhand_weight,
                bones.upperarm_len,
                bones.forearm_len,
                None,
                &parents,
                &mut transforms,
            ) {
                perf.active_hand_ik += 1;
            }
        }
    }

    perf.ik_us = start.elapsed().as_micros() as u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_bone_ik_reaches_target_within_bounds_and_clamps_overextension() {
        let root = Vec3::new(0.0, 1.0, 0.0);
        let l1 = 0.44;
        let l2 = 0.42;
        let pole = Vec3::new(0.6, 0.0, 0.8);

        // Reachable target
        let target = Vec3::new(0.25, 0.45, 0.20);
        let (mid, tip) = solve_two_bone_positions(root, target, pole, l1, l2);
        assert!(mid.is_finite() && tip.is_finite());
        assert!((mid.distance(root) - l1).abs() < 1e-3);
        assert!((tip.distance(mid) - l2).abs() < 1e-3);
        assert!(tip.distance(target) < 1e-3);

        // Over-extended target clamps smoothly to <= 98.5% max reach without NaN
        let far = Vec3::new(0.0, -5.0, 0.0);
        let (far_mid, far_tip) = solve_two_bone_positions(root, far, pole, l1, l2);
        assert!(far_mid.is_finite() && far_tip.is_finite());
        assert!(far_tip.distance(root) <= (l1 + l2) * 0.99);
    }

    #[test]
    fn torso_exclusion_capsule_pushes_penetrating_knee_outward() {
        let a = Vec3::new(0.0, 0.0, -0.25);
        let b = Vec3::new(0.0, 0.0, 0.25);
        let radius = 0.30;
        let inside_left = Vec3::new(0.10, 0.0, 0.0);
        let cleared = push_outside_capsule(inside_left, a, b, radius, 1.0);
        assert!(
            cleared.x >= radius - 1e-3,
            "knee must clear left torso flank"
        );

        let degenerate = Vec3::new(0.0, 0.0, 0.0);
        let cleared_deg = push_outside_capsule(degenerate, a, b, radius, -1.0);
        assert!(cleared_deg.is_finite());
        assert!(cleared_deg.length() >= radius - 1e-3);
    }
}
