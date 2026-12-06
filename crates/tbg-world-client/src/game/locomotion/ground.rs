//! Anchor an authored stance to the dressed ground and preserve the ankle's bending plane.

use super::{Locomotion, contacts::Contacts};
use crate::{
    assets::AnimalChain,
    game::{
        avatar::AvatarState,
        ik::{BoneFrames, solve_two_bone_positions},
        world_dressing::Dressing,
    },
};
use bevy::prelude::*;

pub(super) fn plant(
    gait: &mut Locomotion,
    chain: &AnimalChain,
    contacts: Contacts,
    state: &AvatarState,
    dt: f32,
    ground: &Dressing,
    frames: &mut BoneFrames,
) {
    // The legs below compose their own short chains; only the pelvis frame is shared.
    frames.clear();
    let mut previous_parent: Option<(Entity, GlobalTransform)> = None;
    for (i, chain) in chain.feet.iter().enumerate() {
        let weight = gait.support[i];
        if weight < 0.015 && !gait.feet[i].repositioning() {
            gait.feet[i] = Default::default();
            continue;
        }
        let Some([upper, lower, toe]) = *chain else {
            continue;
        };
        let Some(pelvis) = frames.parent(upper) else {
            continue;
        };
        // Paired hind legs share the pelvis. IK rotates its children, so the parent's
        // live transform stays valid for the other leg during this pass.
        let base = match previous_parent {
            Some((id, pose)) if id == pelvis => pose,
            _ => {
                let Some(pose) = frames.world(pelvis) else {
                    continue;
                };
                previous_parent = Some((pelvis, pose));
                pose
            }
        };
        let (Some(a), Some(b), Some(c)) =
            (frames.local(upper), frames.local(lower), frames.local(toe))
        else {
            continue;
        };
        // All published leg chains are direct children. Compose this short chain once using
        // this frame's animated pose; GlobalTransform still belongs to the preceding frame.
        let a = base * a;
        let b = a * b;
        let c = b * c;
        let tip = c.translation();
        let first = b.translation() - a.translation();
        let last = tip - b.translation();
        let (l1, l2) = (first.length(), last.length());
        if l1.min(l2) < 0.04 {
            continue;
        }
        // A planted or landing foot already owns a world-space contact. Sample the
        // terrain when acquiring or moving that contact, including a pivot's swing.
        let soil_y = match gait.feet[i].contact_height() {
            Some(height) => height,
            None => {
                let Some(height) = ground.height_at(tip.xz()) else {
                    continue;
                };
                height + contacts.toe_height(i) * state.scale
            }
        };
        let target = gait.feet[i].target(
            tip,
            a.translation(),
            l1 + l2,
            soil_y,
            weight,
            state.speed,
            dt,
        );
        if target.distance_squared(tip) < 0.000_001 {
            continue;
        }
        let pole = anatomical_pole(a.translation(), b.translation(), tip, state.yaw, i < 2);
        let (joint, end) = solve_two_bone_positions(a.translation(), target, pole, l1, l2);
        let upper_delta = Quat::from_rotation_arc(
            first / l1,
            (joint - a.translation()).normalize_or(first / l1),
        );
        let rotated_last = upper_delta * (last / l2);
        let lower_delta =
            Quat::from_rotation_arc(rotated_last, (end - joint).normalize_or(rotated_last));
        rotate_in_world(upper, base.rotation(), upper_delta, frames);
        rotate_in_world(lower, upper_delta * a.rotation(), lower_delta, frames);
    }
}

/// Bend direction orthogonal to the current animated chord `root -> tip`.
///
/// Passing the raw upper-segment vector as the two-bone pole hint degrades near collinearity
/// whenever the ground target crosses the animated shin/forearm line, amplifying small lateral
/// offsets into an unnatural sideways knee/ankle snap. Orthogonalizing against the current chord
/// keeps the pole perpendicular to the reach axis and falls back deterministically to the mount's
/// sagittal plane when the lower limb approaches full extension.
fn anatomical_pole(root: Vec3, mid: Vec3, tip: Vec3, yaw: f32, hind: bool) -> Vec3 {
    let first = mid - root;
    let chord = (tip - root).normalize_or_zero();
    let bend = if chord.length_squared() > 0.5 {
        first - chord * first.dot(chord)
    } else {
        Vec3::ZERO
    };
    if bend.length_squared() > 1e-4 {
        bend.normalize()
    } else {
        // Nearly straight lower limb: hind ankles bend backward (-forward), fore wrists forward.
        let forward = Quat::from_rotation_y(yaw) * Vec3::Z;
        if hind { -forward } else { forward }
    }
}

pub(super) fn rotate_in_world(bone: Entity, parent: Quat, delta: Quat, frames: &mut BoneFrames) {
    if let Some(local) = frames.local_mut(bone) {
        local.rotation = (parent.inverse() * delta * parent * local.rotation).normalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anatomical_pole_stays_in_sagittal_plane_when_target_crosses_upper_segment() {
        // Digitigrade hind shin -> foot -> toe facing +Z with a slight 1.5 cm lateral rest offset.
        let root = Vec3::new(0.18, 0.70, 0.06);
        let mid = Vec3::new(0.165, 0.28, -0.34);
        let tip = Vec3::new(0.16, 0.05, -0.22);
        let l1 = root.distance(mid);
        let l2 = mid.distance(tip);

        // Ground contact sits directly along the upper-segment direction from `root`,
        // where raw `first` as pole hint collapses toward lateral noise.
        let target = root + (mid - root).normalize() * (l1 + l2 * 0.72);
        let pole = anatomical_pole(root, mid, tip, 0.0, true);
        let (joint, _) = solve_two_bone_positions(root, target, pole, l1, l2);

        // Joint must remain backward (-Z) and within 3 cm laterally of the root-target chord.
        assert!(
            joint.z < root.z,
            "hind ankle must flex backward, got {joint:?}"
        );
        assert!(
            (joint.x - root.x).abs() < 0.03,
            "hind ankle must not snap sideways: root.x={}, joint.x={}",
            root.x,
            joint.x
        );
    }

    #[test]
    fn straight_lower_limb_uses_deterministic_sagittal_fallback() {
        let root = Vec3::new(0.15, 0.70, 0.0);
        let mid = Vec3::new(0.15, 0.35, 0.0);
        let tip = Vec3::new(0.15, 0.0, 0.0);

        let hind = anatomical_pole(root, mid, tip, 0.0, true);
        let fore = anatomical_pole(root, mid, tip, 0.0, false);
        assert!((hind - Vec3::NEG_Z).length() < 1e-5);
        assert!((fore - Vec3::Z).length() < 1e-5);
    }
}
