//! Apply braking pitch and turn lag to the head and tail of a mounted animal.

use crate::{
    assets::AnimalChain,
    game::{
        avatar::{AvatarState, AvatarTarget},
        ik::compose_to_world,
        scene::Pooled,
    },
};
use bevy::prelude::*;
use tbg_world_protocol::EntityLife;

pub(in crate::game) fn apply(
    animals: Query<(&AvatarTarget, &AvatarState, &AnimalChain), Without<Pooled>>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    for (target, state, chain) in &animals {
        if !target.saddled || state.visual_life == EntityLife::Defeated {
            continue;
        }
        let pitch = (state.acceleration * 0.013).clamp(-0.085, 0.085);
        let yaw = (-state.yaw_rate * state.speed * 0.009).clamp(-0.12, 0.12);
        if pitch.abs() + yaw.abs() < 0.003 {
            continue;
        }
        let right = Quat::from_rotation_y(state.yaw) * Vec3::X;
        for (bone, a, b) in [
            (chain.neck, 0.68, 0.28),
            (chain.head, 0.32, -0.16),
            (chain.tail, -0.72, 0.86),
        ] {
            if let Some(parent) = parents
                .get(bone)
                .ok()
                .and_then(|p| compose_to_world(p.parent(), &parents, &transforms))
            {
                let basis = parent.rotation();
                let world =
                    Quat::from_rotation_y(yaw * b) * Quat::from_axis_angle(right, pitch * a);
                if let Ok(mut tf) = transforms.get_mut(bone) {
                    tf.rotation = (basis.inverse() * world * basis * tf.rotation).normalize();
                }
            }
        }
    }
}
