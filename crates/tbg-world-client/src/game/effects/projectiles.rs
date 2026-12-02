//! Socket-aligned launches, fletched bolt flight, tracer ribbons, and target contact.

use super::{
    PendingShots,
    assets::{Bolt, EffectAssets, Fading, Kind, Telegraph},
    particles, plume,
};
use crate::{
    assets::ResolvedSockets,
    game::{mount_profile::weapon_profile, riders::Equipped, scene::WorldCamera},
};
use bevy::{light::NotShadowCaster, prelude::*};

pub(super) fn update_projectiles(
    commands: &mut Commands,
    assets: &EffectAssets,
    bolts: &mut Query<(Entity, &Bolt, &mut Transform), (Without<Fading>, Without<Telegraph>)>,
    fading: &mut Query<(Entity, &Fading, &mut Transform), (Without<Telegraph>, Without<Bolt>)>,
    now: f32,
) {
    for (entity, bolt, mut tf) in bolts.iter_mut() {
        let t = ((now - bolt.born) / bolt.flight_s).clamp(0.0, 1.0);
        let dir = (bolt.end - bolt.start + Vec3::Y * (4.0 * bolt.arc_m * (1.0 - 2.0 * t)))
            .normalize_or(Vec3::Z);
        if t >= 1.0 {
            commands.entity(entity).despawn();
            if bolt.contact {
                particles::spray(commands, assets, bolt.end, -dir, false, 3, now);
                if bolt.weapon > 0 {
                    particles::spray(commands, assets, bolt.end, -dir, true, 2, now);
                }
            }
        } else {
            tf.translation =
                bolt.start.lerp(bolt.end, t) + Vec3::Y * (bolt.arc_m * 4.0 * t * (1.0 - t));
            tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
        }
    }
    for (entity, effect, mut tf) in fading.iter_mut() {
        let age = now - effect.born;
        let scale = match effect.kind {
            Kind::Order if age < 0.5 => 1.3 * (1.0 - age / 0.5).powi(3),
            Kind::Growth if age < 1.1 => {
                let t = age / 1.1;
                (0.6 + 2.6 * (1.0 - (1.0 - t).powi(3))) * (1.0 - t.powi(3))
            }
            _ => {
                commands.entity(entity).despawn();
                continue;
            }
        };
        tf.scale = Vec3::splat(scale.max(0.001));
    }
}

/// Transform propagation resolves both weapon sockets before any visual is emitted.
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn spawn_from_muzzle_sockets(
    mut commands: Commands,
    assets: Res<EffectAssets>,
    mut pending: ResMut<PendingShots>,
    time: Res<Time>,
    mut vapor: ResMut<Assets<plume::Vapor>>,
    equipped_q: Query<&Equipped>,
    sockets_q: Query<&ResolvedSockets>,
    globals: Query<&GlobalTransform>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    mut motion: Query<&mut crate::game::secondary_motion::SecondaryMotion>,
) {
    if pending.0.is_empty() {
        return;
    }
    let view = camera
        .single()
        .map(GlobalTransform::rotation)
        .unwrap_or(Quat::IDENTITY);
    for shot in pending.0.drain(..) {
        let socket = equipped_q
            .get(shot.shooter)
            .ok()
            .and_then(|eq| eq.active_weapon())
            .and_then(|weapon| sockets_q.get(weapon).ok())
            .and_then(|sockets| sockets.entities.get("projectile_origin"))
            .and_then(|node| Some((*node, *globals.get(*node).ok()?)));
        let muzzle = socket
            .map(|(_, tf)| tf.translation())
            .unwrap_or(shot.fallback_origin);
        let dir = (shot.dest - muzzle).normalize_or(shot.forward);
        let bore = socket.map_or(dir, |(_, tf)| tf.rotation() * Vec3::Z);
        let profile = weapon_profile(shot.weapon_id);
        let rider = equipped_q
            .get(shot.shooter)
            .ok()
            .and_then(|eq| eq.rider_human)
            .unwrap_or(shot.shooter);
        if let Ok(mut spring) = motion.get_mut(rider) {
            spring.kick(profile.recoil_kick);
        }
        if profile.muzzle_flash {
            particles::muzzle(
                &mut commands,
                &assets,
                socket,
                muzzle,
                bore,
                profile.id == 1,
                shot.now,
            );
        } else {
            particles::streak(
                &mut commands,
                &assets.snap,
                &assets.air,
                muzzle,
                bore,
                Vec3::splat(0.28),
                bore * 0.78,
                0.0,
                shot.now,
                0.085,
            );
        }
        if profile.smoke_puff {
            plume::emit(
                &mut commands,
                &assets,
                &mut vapor,
                &time,
                muzzle,
                bore,
                profile.id == 1,
                view,
            );
        }
        let dist = muzzle.distance(shot.dest);
        let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(dir).normalize_or(Vec3::Y);
        for i in 0..profile.pellets {
            let angle = f32::from(i) * std::f32::consts::TAU / f32::from(profile.pellets) + 0.35;
            let end = shot.dest
                + (right * angle.cos() + up * angle.sin() * 0.55)
                    * dist
                    * profile.spread_rad
                    * 0.65;
            let flight_s = (muzzle.distance(end) / profile.projectile_speed_mps).clamp(0.05, 0.55);
            let direction = (end - muzzle).normalize_or(dir);
            let mut projectile = commands.spawn((
                Transform::from_translation(muzzle)
                    .with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, direction)),
                Visibility::default(),
                Bolt {
                    start: muzzle,
                    end,
                    born: shot.now,
                    flight_s,
                    arc_m: if profile.id == 0 { 0.07 } else { 0.012 },
                    weapon: profile.id,
                    contact: shot.contact,
                },
            ));
            if profile.id == 0 {
                projectile.insert((
                    Mesh3d(assets.bolt.clone()),
                    MeshMaterial3d(assets.shaft.clone()),
                    NotShadowCaster,
                ));
            }
            let size = profile.projectile_size;
            let (material, size, offset) = if profile.id == 0 {
                (&assets.air, Vec3::new(0.012, 0.012, 0.43), 0.36)
            } else {
                (&assets.tracer[usize::from(profile.id)], size, 0.0)
            };
            projectile.with_child((
                Mesh3d(assets.streak.clone()),
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
                Transform::from_translation(Vec3::Z * offset).with_scale(size),
            ));
        }
    }
}
