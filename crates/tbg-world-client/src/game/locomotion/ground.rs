//! Anchor an authored stance to the dressed ground and preserve the ankle's bending plane.

use super::{Locomotion, contacts::Contacts};
use crate::{
    assets::AnimalChain,
    game::{
        ik::{compose_to_world, solve_two_bone_positions},
        world_dressing::Dressing,
    },
};
use bevy::prelude::*;

pub(super) fn plant(
    gait: &mut Locomotion,
    chain: &AnimalChain,
    contacts: Contacts,
    scale: f32,
    ground: &Dressing,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) {
    for (i, chain) in chain.feet.iter().enumerate() {
        let weight = gait.support[i];
        if weight < 0.015 || chain.is_none() {
            gait.anchors[i] = None;
            continue;
        }
        let Some([upper, lower, toe]) = *chain else {
            continue;
        };
        let Ok(parent) = parents.get(upper) else {
            continue;
        };
        let Some(base) = compose_to_world(parent.parent(), parents, transforms) else {
            continue;
        };
        let (Ok(a), Ok(b), Ok(c)) = (
            transforms.get(upper),
            transforms.get(lower),
            transforms.get(toe),
        ) else {
            continue;
        };
        // All published leg chains are direct children. Compose this short chain once using
        // this frame's animated pose; GlobalTransform still belongs to the preceding frame.
        let a = base * *a;
        let b = a * *b;
        let c = b * *c;
        let tip = c.translation();
        let Some(anchor) = gait.anchors[i].or_else(|| {
            let y = ground.height_at(tip.xz())? + contacts.toe_height * scale;
            Some(Vec3::new(tip.x, y, tip.z))
        }) else {
            continue;
        };
        gait.anchors[i] = Some(anchor);
        let correction = (anchor - tip).clamp_length_max(0.22 * scale) * weight;
        if correction.length_squared() < 0.000_001 {
            continue;
        }
        let first = b.translation() - a.translation();
        let last = tip - b.translation();
        let (l1, l2) = (first.length(), last.length());
        if l1.min(l2) < 0.04 {
            continue;
        }
        let (joint, end) =
            solve_two_bone_positions(a.translation(), tip + correction, first, l1, l2);
        let upper_delta = Quat::from_rotation_arc(
            first / l1,
            (joint - a.translation()).normalize_or(first / l1),
        );
        let rotated_last = upper_delta * (last / l2);
        let lower_delta =
            Quat::from_rotation_arc(rotated_last, (end - joint).normalize_or(rotated_last));
        rotate_in_world(upper, base.rotation(), upper_delta, transforms);
        rotate_in_world(lower, upper_delta * a.rotation(), lower_delta, transforms);
    }
}

pub(super) fn rotate_in_world(
    bone: Entity,
    parent: Quat,
    delta: Quat,
    transforms: &mut Query<&mut Transform>,
) {
    if let Ok(mut local) = transforms.get_mut(bone) {
        local.rotation = (parent.inverse() * delta * parent * local.rotation).normalize();
    }
}
