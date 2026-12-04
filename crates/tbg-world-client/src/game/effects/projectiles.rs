//! Socket-aligned launches, fletched bolt flight, tracer ribbons, and target contact.

use super::{
    Body, ImpactTiming, PendingShot, PendingShots,
    assets::{Bolt, EffectAssets, Fading, Telegraph},
    contacts::{MAX_FLIGHT_S, MAX_POSE_WAIT_S, SOCKET_WAIT_S, aim_point},
    particles, plume,
    pool::EffectPool,
};
use crate::{
    assets::ResolvedSockets,
    game::{
        avatar::{AvatarState, AvatarTarget},
        cues::{Cue, CueKind, PresentationCues},
        mount_profile::{WeaponVisualProfile, weapon_profile},
        riders::Equipped,
        scene::{Pooled, WorldCamera},
    },
};
use bevy::prelude::*;

pub(super) fn update_projectiles(
    commands: &mut Commands,
    pool: &EffectPool,
    assets: &EffectAssets,
    bolts: &mut Query<(Entity, &mut Bolt, &mut Transform), (Without<Fading>, Without<Telegraph>)>,
    fading: &mut Query<(Entity, &Fading, &mut Transform), (Without<Telegraph>, Without<Bolt>)>,
    bodies: &[Body],
    cues: &mut PresentationCues,
    now: f32,
) {
    for (entity, mut bolt, mut tf) in bolts.iter_mut() {
        let arrival = bolt.born + bolt.flight_s;
        let t = if now >= arrival {
            1.0
        } else {
            ((now - bolt.born) / bolt.flight_s).max(0.0)
        };
        if let Some(body) = bodies.iter().find(|body| body.1 == bolt.target) {
            bolt.end = aim_point(body.2, body.3) + bolt.offset;
        }
        let dir = (bolt.end - bolt.start + Vec3::Y * (4.0 * bolt.arc_m * (1.0 - 2.0 * t)))
            .normalize_or(Vec3::Z);
        if t >= 1.0 {
            if bolt.first_contact {
                bolt.first_contact = false;
                // Sound and hit feedback share the frame at which the projectile visibly lands.
                cues.push(Cue {
                    source: bolt.shot.0,
                    at: bolt.end,
                    kind: CueKind::Impact {
                        weapon_id: bolt.weapon,
                        seq: bolt.shot.1,
                    },
                    due: now,
                });
                debug!(victim = ?bolt.target, weapon = bolt.weapon,
                    ?arrival, frame_time = now, endpoint = ?bolt.end, "Confirmed projectile arrived");
            }
            if super::fires_arrow(bolt.weapon) && now < arrival + 0.24 {
                tf.translation = bolt.end + dir * 0.07;
                tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
                continue;
            }
            commands
                .entity(entity)
                .remove::<Bolt>()
                .insert(Visibility::Hidden);
            if !super::fires_arrow(bolt.weapon) {
                particles::spray(commands, pool, assets, bolt.end, -dir, false, 3, now);
                if !super::fires_shaft(bolt.weapon) {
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
        if age >= 1.1 {
            commands.entity(entity).despawn();
            continue;
        }
        let t = age / 1.1;
        let scale = (0.6 + 2.6 * (1.0 - (1.0 - t).powi(3))) * (1.0 - t.powi(3));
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
    mut impacts: ResMut<ImpactTiming>,
    mut cues: ResMut<PresentationCues>,
    time: Res<Time>,
    mut vapor: ResMut<Assets<plume::Vapor>>,
    equipped_q: Query<&Equipped>,
    sockets_q: Query<&ResolvedSockets>,
    globals: Query<&GlobalTransform>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    mut motion: Query<&mut crate::game::secondary_motion::SecondaryMotion>,
    avatars: Query<(&AvatarTarget, &AvatarState), Without<Pooled>>,
    mut waiting: Local<Vec<PendingShot>>,
) {
    if pending.0.is_empty() {
        return;
    }
    let view = camera
        .single()
        .map(GlobalTransform::rotation)
        .unwrap_or(Quat::IDENTITY);
    let launch_time = time.elapsed_secs();
    for mut shot in pending.0.drain(..) {
        let has_pose = avatars
            .get(shot.shooter)
            .is_ok_and(|(target, _)| target.action_seq == shot.key.1);
        if shot.pose_ready_at.is_none() && !has_pose && launch_time - shot.now < MAX_POSE_WAIT_S {
            waiting.push(shot);
            continue;
        }
        let ready_at = *shot.pose_ready_at.get_or_insert(launch_time);
        let socket = equipped_q
            .get(shot.shooter)
            .ok()
            .filter(|eq| eq.weapon_id == shot.weapon_id && !eq.stowed)
            .and_then(|eq| eq.active_weapon())
            .and_then(|weapon| sockets_q.get(weapon).ok())
            .and_then(|sockets| sockets.entities.get("projectile_origin"))
            .and_then(|node| Some((*node, *globals.get(*node).ok()?)));
        if socket.is_none() && launch_time - ready_at < SOCKET_WAIT_S {
            waiting.push(shot);
            continue;
        }
        let (muzzle, bore) = socket.map_or((shot.origin, shot.forward), |(_, transform)| {
            (transform.translation(), transform.rotation() * Vec3::Z)
        });
        let profile = weapon_profile(shot.weapon_id);
        let rider = equipped_q
            .get(shot.shooter)
            .ok()
            .and_then(|eq| eq.rider_human)
            .unwrap_or(shot.shooter);
        if let Ok(mut spring) = motion.get_mut(rider) {
            spring.kick(profile.recoil_kick);
        }
        // One audible release per barrel, on the frame its flash, recoil and projectile appear.
        for (burst, &(_, delay)) in particles::bursts(profile.id).iter().enumerate() {
            cues.push(Cue {
                source: shot.key.0,
                at: muzzle,
                kind: CueKind::Shot {
                    weapon_id: profile.id,
                    seq: shot.key.1,
                    burst: burst as u8,
                },
                due: launch_time + delay,
            });
        }
        if let Some((node, transform)) = socket.filter(|_| profile.muzzle_flash) {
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
        } else if socket.is_some() && !profile.muzzle_flash {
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
        if socket.is_some() && profile.smoke_puff {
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
        // An observer can see a muzzle at the edge of the interest area while
        // the hit target is outside it. The snapshot has no trajectory to draw.
        let Some((victim, snapshot)) = shot.contact else {
            continue;
        };
        let dest = avatars
            .iter()
            .find(|(target, _)| target.key == victim)
            .map_or(snapshot, |(target, state)| {
                aim_point(state.shown, target.aim_height * state.scale)
            });
        let dir = (dest - muzzle).normalize_or(bore);
        let dist = muzzle.distance(dest);
        let flight_s = (dist / profile.projectile_speed_mps).clamp(0.05, MAX_FLIGHT_S);
        impacts.launched(shot.key, launch_time + flight_s);
        debug!(shooter = ?shot.key.0, sequence = shot.key.1, weapon = profile.id,
            ?victim, flight_s, ?muzzle, ?dest,
            "Confirmed projectile launched");
        for i in 0..profile.pellets {
            let offset = spread(profile, dir, dist, i);
            let end = dest + offset;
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
                first_contact: i == 0,
                target: victim,
                offset,
                shot: shot.key,
            });
        }
    }
    std::mem::swap(&mut pending.0, &mut *waiting);
}

fn spread(profile: &WeaponVisualProfile, dir: Vec3, distance: f32, pellet: u8) -> Vec3 {
    // Even a scattered volley carries one projectile through the confirmed contact point.
    if pellet == 0 {
        return Vec3::ZERO;
    }
    let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(dir).normalize_or(Vec3::Y);
    let angle = f32::from(pellet) * std::f32::consts::TAU / f32::from(profile.pellets) + 0.35;
    (right * angle.cos() + up * angle.sin() * 0.55) * distance * profile.spread_rad * 0.65
}
