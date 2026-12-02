//! Socket-aligned launches, fletched bolt flight, tracer ribbons, and target contact.

use super::{
    PendingShots,
    assets::{Bolt, EffectAssets, Fading, Kind, Telegraph},
    particles, plume,
    pool::EffectPool,
};
use crate::{
    assets::ResolvedSockets,
    game::{mount_profile::weapon_profile, riders::Equipped, scene::WorldCamera},
};
use bevy::prelude::*;

pub(super) fn update_projectiles(
    commands: &mut Commands,
    pool: &EffectPool,
    assets: &EffectAssets,
    bolts: &mut Query<(Entity, &Bolt, &mut Transform), (Without<Fading>, Without<Telegraph>)>,
    fading: &mut Query<(Entity, &Fading, &mut Transform), (Without<Telegraph>, Without<Bolt>)>,
    bodies: &[(Entity, (u64, u64), Vec3)],
    now: f32,
) {
    for (entity, bolt, mut tf) in bolts.iter_mut() {
        let t = ((now - bolt.born) / bolt.flight_s).clamp(0.0, 1.0);
        let dir = (bolt.end - bolt.start + Vec3::Y * (4.0 * bolt.arc_m * (1.0 - 2.0 * t)))
            .normalize_or(Vec3::Z);
        if t >= 1.0 {
            if bolt.weapon == 4 && bolt.contact && now < bolt.born + bolt.flight_s + 0.24 {
                let anchor = bolt
                    .attached_hit
                    .and_then(|(target, offset)| {
                        bodies
                            .iter()
                            .find(|body| body.0 == target)
                            .map(|body| body.2 + offset)
                    })
                    .unwrap_or(bolt.end);
                tf.translation = anchor + dir * 0.07;
                tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
                continue;
            }
            commands
                .entity(entity)
                .remove::<Bolt>()
                .insert(Visibility::Hidden);
            if bolt.contact && bolt.weapon != 4 {
                particles::spray(commands, pool, assets, bolt.end, -dir, false, 3, now);
                if !matches!(bolt.weapon, 0 | 4) {
                    particles::spray(commands, pool, assets, bolt.end, -dir, true, 2, now);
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
    pool: Res<EffectPool>,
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
    let mut waiting = Vec::new();
    for shot in pending.0.drain(..) {
        let socket = equipped_q
            .get(shot.shooter)
            .ok()
            .filter(|eq| eq.weapon_id == shot.weapon_id && !eq.stowed)
            .and_then(|eq| eq.active_weapon())
            .and_then(|weapon| sockets_q.get(weapon).ok())
            .and_then(|sockets| sockets.entities.get("projectile_origin"))
            .and_then(|node| Some((*node, *globals.get(*node).ok()?)));
        let Some((node, transform)) = socket else {
            // A late-loading model may appear just after the replicated shot.
            if time.elapsed_secs() - shot.now < 0.18 {
                waiting.push(shot);
            }
            continue;
        };
        let launch_time = time.elapsed_secs();
        let muzzle = transform.translation();
        let bore = transform.rotation() * Vec3::Z;
        let dir = (shot.dest - muzzle).normalize_or(bore);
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
                &pool,
                &assets,
                (node, transform),
                muzzle,
                bore,
                profile.id,
                launch_time,
            );
        } else {
            particles::streak(
                &mut commands,
                &pool,
                &assets.snap,
                &assets.air,
                muzzle,
                bore,
                Vec3::splat(0.28),
                bore * 0.78,
                0.0,
                launch_time,
                0.085,
            );
        }
        if profile.smoke_puff {
            plume::emit(
                &mut commands,
                &pool,
                &mut vapor,
                &time,
                muzzle,
                bore,
                profile.id,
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
            let bolt = pool.projectiles[usize::from(profile.id)].take();
            bolt.place(
                &mut commands,
                Transform::from_translation(muzzle)
                    .with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, direction)),
            );
            commands.entity(bolt.root).insert(Bolt {
                start: muzzle,
                end,
                born: launch_time,
                flight_s,
                arc_m: match profile.id {
                    0 => 0.07,
                    4 => 0.115,
                    _ => 0.012,
                },
                weapon: profile.id,
                contact: shot.contact,
                attached_hit: shot.attached_hit,
            });
        }
    }
    pending.0.extend(waiting);
}
