//! Telegraphed creature charge strip visuals (`ADR-0025`).

use bevy::prelude::*;

use super::Seen;
use super::WINDUP;
use super::assets::{Bolt, EffectAssets, Fading, Telegraph, WINDUP_SECONDS};
use crate::assets::{AnimationBinding, AssetInstance};
use crate::game::{
    avatar::{AvatarState, AvatarTarget},
    scene::Pooled,
};

pub(super) fn spawn_telegraph(
    commands: &mut Commands,
    assets: &EffectAssets,
    owner: Entity,
    fill: bool,
    now: f32,
    (length, width): (f32, f32),
) {
    let material = if fill {
        assets.warning_fill.clone()
    } else {
        assets.warning.clone()
    };
    commands.spawn((
        Mesh3d(assets.strip.clone()),
        MeshMaterial3d(material),
        bevy::light::NotShadowCaster,
        Transform::from_scale(Vec3::new(width, 1.0, if fill { 0.001 } else { length })),
        Telegraph {
            owner,
            fill,
            born: now,
        },
    ));
}

#[allow(clippy::type_complexity)]
pub(super) fn update_telegraphs(
    commands: &mut Commands,
    avatars: &Query<
        (
            Entity,
            &AvatarTarget,
            &mut AvatarState,
            &AssetInstance,
            Option<&AnimationBinding>,
        ),
        Without<Pooled>,
    >,
    telegraphs: &mut Query<(Entity, &Telegraph, &mut Transform), (Without<Fading>, Without<Bolt>)>,
    seen: &mut Seen,
    now: f32,
) {
    for (entity, telegraph, mut transform) in telegraphs.iter_mut() {
        let Ok((_, target, state, ..)) = avatars.get(telegraph.owner) else {
            commands.entity(entity).despawn();
            continue;
        };
        let Some((length, width)) = target.charge.filter(|_| target.action == WINDUP) else {
            commands.entity(entity).despawn();
            seen.warned.retain(|owner| *owner != telegraph.owner);
            continue;
        };
        let rotation = Quat::from_rotation_y(state.yaw);
        transform.translation = state.shown + Vec3::Y * 0.04 + rotation * Vec3::Z * (width * 0.3);
        transform.rotation = rotation;
        let progress = ((now - telegraph.born) / WINDUP_SECONDS).clamp(0.02, 1.0);
        transform.scale = Vec3::new(
            width,
            1.0,
            if telegraph.fill {
                length * progress
            } else {
                length
            },
        );
    }
}
