//! Anchor an authored stance to the dressed ground and preserve the ankle's bending plane.

use super::{Locomotion, contacts::Contacts};
use crate::{
    assets::AnimalChain,
    game::{
        avatar::AvatarState,
        ik::{compose_to_world, solve_two_bone_positions},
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
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) {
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
        let Ok(parent) = parents.get(upper) else {
            continue;
        };
        // Paired hind legs share the pelvis. IK rotates its children, so the parent's
        // live transform stays valid for the other leg during this pass.
        let pelvis = parent.parent();
        let base = match previous_parent {
            Some((id, pose)) if id == pelvis => pose,
            _ => {
                let Some(pose) = compose_to_world(pelvis, parents, transforms) else {
                    continue;
                };
                previous_parent = Some((pelvis, pose));
                pose
            }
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
                height + contacts.toe_height * state.scale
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
        let (joint, end) = solve_two_bone_positions(a.translation(), target, first, l1, l2);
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
