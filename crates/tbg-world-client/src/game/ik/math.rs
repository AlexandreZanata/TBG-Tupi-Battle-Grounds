//! Analytical two-bone IK math, hierarchical transform composition, and torso capsule exclusion.

use bevy::prelude::*;

use super::clearance::Flank;

/// Pure analytical two-bone IK solver in a common coordinate space.
pub(in crate::game) fn solve_two_bone_positions(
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

    let cos_a = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-0.999, 0.999);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();

    let mut bend = pole_hint - axis * pole_hint.dot(axis);
    if bend.length_squared() < 1e-6 {
        bend = axis.any_orthonormal_vector();
    } else {
        bend = bend.normalize();
    }

    let joint = root + (axis * cos_a + bend * sin_a) * l1;
    (joint, clamped_target)
}

/// Compose an entity's full world transform from live `Transform` components up to root.
pub(in crate::game) fn compose_to_world(
    entity: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<GlobalTransform> {
    let mut acc = GlobalTransform::IDENTITY;
    let mut current = entity;
    for _ in 0..48 {
        acc = GlobalTransform::from(*transforms.get(current).ok()?) * acc;
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => break,
        }
    }
    Some(acc)
}

/// Read-only world transform composition from live `Transform` components up to root.
pub(in crate::game) fn compose_to_world_ref<F: bevy::ecs::query::QueryFilter>(
    entity: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&Transform, F>,
) -> Option<GlobalTransform> {
    let mut acc = GlobalTransform::IDENTITY;
    let mut current = entity;
    for _ in 0..48 {
        acc = GlobalTransform::from(*transforms.get(current).ok()?) * acc;
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => break,
        }
    }
    Some(acc)
}

/// Apply analytical two-bone IK rotation directly onto `(upper_bone, lower_bone)` local transforms.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_two_bone_chain(
    upper: Entity,
    lower: Entity,
    tip: Entity,
    target_world: Vec3,
    pole_world: Vec3,
    weight: f32,
    fallback_l1: f32,
    fallback_l2: f32,
    flank: Option<Flank>,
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

    let (solved_mid, solved_tip) = match flank {
        Some(flank) => flank.place_leg(p_root, target_world, pole_world, l1, l2),
        None => solve_two_bone_positions(p_root, target_world, pole_world, l1, l2),
    };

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
