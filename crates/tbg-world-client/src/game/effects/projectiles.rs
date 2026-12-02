//! Live muzzle-socket projectile spawning and in-flight bolt / fading particle stepping (`MOTION07`).

use bevy::prelude::*;

use super::PendingShots;
use super::assets::{Bolt, EffectAssets, Fading, Kind, Telegraph, spawn};
use crate::assets::ResolvedSockets;
use crate::game::{mount_profile::weapon_profile, riders::Equipped};

pub(super) fn update_projectiles(
    commands: &mut Commands,
    assets: &EffectAssets,
    bolts: &mut Query<(Entity, &Bolt, &mut Transform), (Without<Fading>, Without<Telegraph>)>,
    fading: &mut Query<(Entity, &Fading, &mut Transform), (Without<Telegraph>, Without<Bolt>)>,
    now: f32,
    dt: f32,
) {
    for (entity, bolt, mut transform) in bolts.iter_mut() {
        let t = (now - bolt.born) / bolt.flight_s;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            spawn(commands, assets, Kind::Impact, bolt.end, Vec3::ZERO, now);
        } else {
            let arc = Vec3::Y * (bolt.arc_m * 4.0 * t * (1.0 - t));
            transform.translation = bolt.start.lerp(bolt.end, t) + arc;
        }
    }
    for (entity, effect, mut transform) in fading.iter_mut() {
        let t = (now - effect.born) / effect.kind.seconds();
        if t >= 1.0 {
            commands.entity(entity).despawn();
        } else {
            transform.translation += effect.drift * dt;
            transform.scale = Vec3::splat(effect.kind.scale(t).max(0.001));
        }
    }
}

/// Runs in `PostUpdate` strictly AFTER `TransformSystems::Propagate` so every
/// projectile and flintlock flash spawns from the exact live `socket_projectile_origin`!
pub(in crate::game) fn spawn_from_muzzle_sockets(
    mut commands: Commands,
    assets: Res<EffectAssets>,
    mut pending: ResMut<PendingShots>,
    equipped_q: Query<&Equipped>,
    sockets_q: Query<&ResolvedSockets>,
    globals: Query<&GlobalTransform>,
) {
    if pending.0.is_empty() {
        return;
    }
    for shot in pending.0.drain(..) {
        let muzzle = equipped_q
            .get(shot.shooter)
            .ok()
            .and_then(|eq| eq.active_weapon())
            .and_then(|weapon| sockets_q.get(weapon).ok())
            .and_then(|sockets| sockets.entities.get("projectile_origin").copied())
            .and_then(|node| globals.get(node).ok())
            .map(GlobalTransform::translation)
            .unwrap_or(shot.fallback_origin);

        let profile = weapon_profile(shot.weapon_id);
        let dir = (shot.dest - muzzle).normalize_or(shot.forward);

        if profile.muzzle_flash {
            spawn(
                &mut commands,
                &assets,
                Kind::MuzzleFlash,
                muzzle + dir * 0.04,
                dir * 0.5,
                shot.now,
            );
        }
        if profile.smoke_puff {
            spawn(
                &mut commands,
                &assets,
                Kind::GunSmoke,
                muzzle + dir * 0.14,
                dir * 0.9 + Vec3::Y * 0.55,
                shot.now,
            );
        }

        let (mesh, material, arc_m) = match profile.id {
            1 => (assets.pellet.clone(), assets.pellet_material.clone(), 0.02),
            2 => (assets.slug.clone(), assets.slug_material.clone(), 0.01),
            _ => (assets.bolt.clone(), assets.bolt_material.clone(), 0.06),
        };
        let dist = muzzle.distance(shot.dest).max(0.5);
        let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(dir).normalize_or(Vec3::Y);
        let pellets = usize::from(profile.pellets.max(1));

        for idx in 0..pellets {
            let spread_end = if pellets == 1 {
                shot.dest
            } else {
                let angle = idx as f32 * std::f32::consts::TAU / pellets as f32 + 0.35;
                let radius = dist * profile.spread_rad * 0.65;
                shot.dest + (right * angle.cos() + up * angle.sin() * 0.55) * radius
            };
            let flight_s =
                (muzzle.distance(spread_end) / profile.projectile_speed_mps).clamp(0.05, 0.55);
            let transform = Transform::from_translation(muzzle).looking_at(spread_end, Vec3::Y);
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                bevy::light::NotShadowCaster,
                transform,
                Bolt {
                    start: muzzle,
                    end: spread_end,
                    born: shot.now,
                    flight_s,
                    arc_m,
                },
            ));
        }
    }
}
