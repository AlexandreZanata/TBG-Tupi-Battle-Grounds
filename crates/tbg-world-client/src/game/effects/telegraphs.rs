//! Telegraphed creature charge strip visuals (`ADR-0025`).

use bevy::prelude::*;

use super::Seen;
use super::assets::{Bolt, EffectAssets, Fading, Telegraph};
use crate::assets::{AnimationBinding, AssetInstance};
use crate::game::{
    avatar::{AvatarState, AvatarTarget},
    scene::Pooled,
    world_dressing::Dressing,
};

#[derive(Clone, Copy, Debug)]
pub(in crate::game) enum Warning {
    Lane {
        length: f32,
        width: f32,
        seconds: f32,
    },
    Contact {
        radius: f32,
        seconds: f32,
        action: u8,
    },
}

impl Warning {
    fn mesh(self, assets: &EffectAssets) -> Handle<Mesh> {
        match self {
            Self::Lane { .. } => assets.strip.clone(),
            Self::Contact { action, .. } => assets.warning_rings
                [usize::from(action != tbg_world_protocol::ACTION_STOMP)]
            .clone(),
        }
    }

    /// How far the warning reaches from its owner, for fitting it to the ground.
    fn reach(self) -> f32 {
        match self {
            Self::Lane { length, .. } => length,
            Self::Contact { radius, .. } => radius,
        }
    }

    fn transform(self, at: Vec3, yaw: f32, tilt: Quat, fill: bool, age: f32) -> Transform {
        let progress = |seconds: f32| {
            if fill {
                (age / seconds).clamp(0.02, 1.0)
            } else {
                1.0
            }
        };
        let at = at + tilt * Vec3::Y * if fill { 0.052 } else { 0.04 };
        match self {
            Self::Lane {
                length,
                width,
                seconds,
            } => {
                let rotation = tilt * Quat::from_rotation_y(yaw);
                Transform::from_translation(at + rotation * Vec3::Z * (width * 0.3))
                    .with_rotation(rotation)
                    .with_scale(Vec3::new(width, 1.0, length * progress(seconds)))
            }
            Self::Contact {
                radius,
                seconds,
                action,
            } => {
                let heading = yaw
                    + if action == tbg_world_protocol::ACTION_TAIL_SWEEP {
                        std::f32::consts::PI
                    } else {
                        0.0
                    };
                Transform::from_translation(at)
                    .with_rotation(tilt * Quat::from_rotation_y(heading))
                    .with_scale(Vec3::splat(radius * progress(seconds)))
            }
        }
    }
}
pub(super) fn spawn_telegraph(
    commands: &mut Commands,
    assets: &EffectAssets,
    owner: Entity,
    fill: bool,
    now: f32,
    warning: Warning,
) {
    let material = if fill {
        assets.warning_fill.clone()
    } else {
        assets.warning.clone()
    };
    commands.spawn((
        Mesh3d(warning.mesh(assets)),
        MeshMaterial3d(material),
        bevy::light::NotShadowCaster,
        Transform::from_scale(Vec3::ZERO),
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
    ground: &Dressing,
    now: f32,
) {
    for (entity, telegraph, mut transform) in telegraphs.iter_mut() {
        let Ok((_, target, state, ..)) = avatars.get(telegraph.owner) else {
            commands.entity(entity).despawn();
            seen.warned.retain(|owner| *owner != telegraph.owner);
            continue;
        };
        let Some(warning) = target.warning else {
            commands.entity(entity).despawn();
            seen.warned.retain(|owner| *owner != telegraph.owner);
            continue;
        };
        let tilt = ground_tilt(ground, state.shown, target.server_yaw, warning.reach());
        *transform = warning.transform(
            state.shown,
            target.server_yaw,
            tilt,
            telegraph.fill,
            now - telegraph.born,
        );
    }
}

/// The ground's tilt under a warning (ADR-0068): the plane through its anchor, the ground
/// `reach` ahead and the ground `reach` to its side, so a long lane neither floats nor sinks.
fn ground_tilt(ground: &Dressing, at: Vec3, yaw: f32, reach: f32) -> Quat {
    let reach = reach.max(1.0);
    let turn = Quat::from_rotation_y(yaw);
    let on_ground = |offset: Vec3| ground.lift(at + offset);
    let base = on_ground(Vec3::ZERO);
    let ahead = on_ground(turn * Vec3::Z * reach) - base;
    let beside = on_ground(turn * Vec3::X * reach) - base;
    Quat::from_rotation_arc(Vec3::Y, ahead.cross(beside).normalize_or(Vec3::Y))
}
