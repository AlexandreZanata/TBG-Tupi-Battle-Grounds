//! Action feedback, muzzle-socket projectiles, flintlock flash/smoke VFX, and shot deduplication
//! (ADR-0024, ADR-0028, ADR-0030, MOTION07). Presentation only.
//!
//! - Uses the authoritative monotonic `action_seq` counter on every shooter so
//!   each shot spawns **strictly once** (eliminating duplicate bolts forever!).
//! - Spawns projectiles and flintlock muzzle flash/smoke strictly from the live
//!   resolved `socket_projectile_origin` `GlobalTransform` in `PostUpdate` AFTER
//!   `TransformSystems::Propagate` (zero 1-frame socket lag!).
//! - Distinct visual profiles per weapon: carved crossbow bolt (`Besta Tupi`),
//!   flared 4-pellet flintlock blast + smoke (`Bacamarte de Silex`), and fast
//!   gleaming brass rifle slug (`Carabina de Explorador`).

use std::{collections::BTreeMap, f32::consts::FRAC_PI_2, time::Duration};

use bevy::prelude::*;

use super::{
    attack_style::strike_state,
    avatar::{AvatarState, AvatarTarget},
    bodies::Bodies,
    mount_profile::{WeaponVisualProfile, weapon_profile},
    orders::{Order, Orders},
    riders::Equipped,
    scene::Pooled,
    sync::ACTION_SHOOT,
};
use crate::assets::{AnimationBinding, AssetInstance, ResolvedSockets};

const TARGET_SEARCH_M: f32 = 5.0;
const OWN_STRIKE_ECHO_S: f32 = 0.6;
const STRIKE: u8 = 1;
const WINDUP: u8 = 2;

/// Strikes and shots the local player just requested for instant response.
#[derive(Resource, Default)]
pub(super) struct Strikes {
    pub local_started: Option<Duration>,
    pub local_shot: Option<Duration>,
}

/// Pending shot queued during `Update` and materialized in `PostUpdate` after
/// exact weapon `socket_projectile_origin` GlobalTransform propagation (MOTION07).
#[derive(Clone, Copy)]
struct PendingShot {
    shooter: Entity,
    weapon_id: u8,
    dest: Vec3,
    fallback_origin: Vec3,
    forward: Vec3,
    now: f32,
}

#[derive(Resource, Default)]
pub(super) struct PendingShots(Vec<PendingShot>);

#[derive(Clone, Copy)]
enum Kind {
    Order,
    Impact,
    Growth,
    MuzzleFlash,
    GunSmoke,
}

impl Kind {
    const fn seconds(self) -> f32 {
        match self {
            Self::Order => 0.5,
            Self::Impact => 0.30,
            Self::Growth => 1.1,
            Self::MuzzleFlash => 0.09,
            Self::GunSmoke => 0.48,
        }
    }

    fn scale(self, t: f32) -> f32 {
        let eased = 1.0 - (1.0 - t).powi(3);
        match self {
            Self::Order => 1.3 - 1.3 * eased,
            Self::Impact => 0.85 * (std::f32::consts::PI * t).sin(),
            Self::Growth => (0.6 + 2.6 * eased) * (1.0 - t * t * t),
            Self::MuzzleFlash => 0.16 * (1.0 - t * t),
            Self::GunSmoke => (0.08 + 0.30 * eased) * (1.0 - t),
        }
    }
}

#[derive(Resource)]
pub(super) struct EffectAssets {
    ring: Handle<Mesh>,
    burst: Handle<Mesh>,
    strip: Handle<Mesh>,
    bolt: Handle<Mesh>,
    pellet: Handle<Mesh>,
    slug: Handle<Mesh>,
    order: Handle<StandardMaterial>,
    impact: Handle<StandardMaterial>,
    growth: Handle<StandardMaterial>,
    warning: Handle<StandardMaterial>,
    warning_fill: Handle<StandardMaterial>,
    muzzle_flash: Handle<StandardMaterial>,
    gun_smoke: Handle<StandardMaterial>,
    bolt_material: Handle<StandardMaterial>,
    pellet_material: Handle<StandardMaterial>,
    slug_material: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(super) struct Bolt {
    start: Vec3,
    end: Vec3,
    born: f32,
    flight_s: f32,
    arc_m: f32,
}

#[derive(Component)]
pub(super) struct Telegraph {
    owner: Entity,
    fill: bool,
    born: f32,
}

const WINDUP_SECONDS: f32 = 0.8;

#[derive(Component)]
pub(super) struct Fading {
    born: f32,
    kind: Kind,
    drift: Vec3,
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glow = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })
    };
    let (order, impact, growth, warning, warning_fill, muzzle_flash, gun_smoke) = (
        glow(Color::srgba(0.55, 0.98, 0.78, 0.85)),
        glow(Color::srgba(1.0, 0.86, 0.55, 0.72)),
        glow(Color::srgba(1.0, 0.78, 0.30, 0.80)),
        glow(Color::srgba(0.95, 0.25, 0.12, 0.28)),
        glow(Color::srgba(1.0, 0.42, 0.18, 0.55)),
        glow(Color::srgba(1.0, 0.76, 0.28, 0.95)),
        glow(Color::srgba(0.78, 0.76, 0.72, 0.48)),
    );
    let proj_mat = |w: &WeaponVisualProfile, mats: &mut Assets<StandardMaterial>| {
        mats.add(StandardMaterial {
            base_color: w.projectile_color,
            emissive: w.projectile_emissive,
            perceptual_roughness: 0.36,
            metallic: 0.45,
            ..default()
        })
    };
    let bolt_material = proj_mat(weapon_profile(0), &mut materials);
    let pellet_material = proj_mat(weapon_profile(1), &mut materials);
    let slug_material = proj_mat(weapon_profile(2), &mut materials);

    commands.init_resource::<Strikes>();
    commands.init_resource::<PendingShots>();
    commands.insert_resource(EffectAssets {
        ring: meshes.add(Annulus::new(0.42, 0.5)),
        burst: meshes.add(Sphere::new(0.5).mesh().uv(12, 8)),
        strip: meshes.add(
            Plane3d::default()
                .mesh()
                .size(1.0, 1.0)
                .build()
                .translated_by(Vec3::new(0.0, 0.0, 0.5)),
        ),
        bolt: meshes.add(Cuboid::from_size(weapon_profile(0).projectile_size)),
        pellet: meshes.add(Cuboid::from_size(weapon_profile(1).projectile_size)),
        slug: meshes.add(Cuboid::from_size(weapon_profile(2).projectile_size)),
        order,
        impact,
        growth,
        warning,
        warning_fill,
        muzzle_flash,
        gun_smoke,
        bolt_material,
        pellet_material,
        slug_material,
    });
}

#[derive(Default)]
pub(super) struct Seen {
    marker: Option<(tbg_world_core::Position, Duration)>,
    hits: BTreeMap<Entity, u32>,
    scales: BTreeMap<Entity, f32>,
    local_strike_at: f32,
    /// When the local player fires optimistically, absorb the very next server
    /// `action_seq` increment for the local entity so ZERO duplicate shots spawn!
    local_optimistic_pending: bool,
    local_optimistic_at: f32,
    warned: Vec<Entity>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EffectAssets>,
    orders: Res<Orders>,
    bodies: Res<Bodies>,
    mut strikes: ResMut<Strikes>,
    mut pending_shots: ResMut<PendingShots>,
    mut avatars: Query<
        (
            Entity,
            &AvatarTarget,
            &mut AvatarState,
            &AssetInstance,
            Option<&AnimationBinding>,
        ),
        Without<Pooled>,
    >,
    mut fading: Query<(Entity, &Fading, &mut Transform), (Without<Telegraph>, Without<Bolt>)>,
    mut telegraphs: Query<(Entity, &Telegraph, &mut Transform), (Without<Fading>, Without<Bolt>)>,
    mut bolts: Query<(Entity, &Bolt, &mut Transform), (Without<Fading>, Without<Telegraph>)>,
    mut seen: Local<Seen>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs().min(1.0 / 30.0);
    if orders.marker != seen.marker
        && let Some((point, _)) = orders.marker
    {
        let at = Vec3::new(point.x_cm as f32, 0.0, point.z_cm as f32) * 0.01;
        spawn(&mut commands, &assets, Kind::Order, at, Vec3::ZERO, now);
    }
    seen.marker = orders.marker;
    let bodies_seen: Vec<(Entity, (u64, u64), Vec3, String)> = avatars
        .iter()
        .map(|(entity, target, state, instance, _)| {
            (
                entity,
                target.key,
                state.shown,
                instance.id.as_str().to_owned(),
            )
        })
        .collect();
    seen.hits
        .retain(|entity, _| bodies_seen.iter().any(|body| body.0 == *entity));
    seen.scales
        .retain(|entity, _| bodies_seen.iter().any(|body| body.0 == *entity));

    let local_requested = strikes.local_started.take().is_some();
    if local_requested {
        seen.local_strike_at = now;
    }
    let local_shot = strikes.local_shot.take().is_some();
    // Expire unacknowledged optimistic shot flag if rejected by the server.
    if seen.local_optimistic_pending && now - seen.local_optimistic_at > 1.2 {
        seen.local_optimistic_pending = false;
    }

    let engaged = match orders.order {
        Order::Engage(key) => Some(key),
        _ => None,
    };

    for (entity, target, mut state, instance, binding) in &mut avatars {
        // Melee strike trigger.
        let echo = target.local && now - seen.local_strike_at < OWN_STRIKE_ECHO_S;
        let rising = target.action == STRIKE && state.last_action != STRIKE && !echo;
        if (target.local && local_requested) || rising {
            let aim = if target.local { engaged } else { None }
                .or_else(|| nearest(&bodies_seen, entity, state.shown));
            let aimed = aim.and_then(|key| bodies_seen.iter().find(|body| body.1 == key));
            state.attack_pending = Some(strike_state(
                instance.id.as_str(),
                bodies.shape(target.key),
                aimed.map(|body| body.3.as_str()),
                aim.and_then(|key| bodies.shape(key)),
                |name| binding.is_some_and(|binding| binding.node(name).is_some()),
            ));
        }

        // MOTION07: strictly deduplicated ranged shot triggering via monotonic `action_seq`.
        let seq_advanced = target.action_seq != state.last_action_seq;
        let mut fire_now = false;
        if target.local && local_shot {
            fire_now = true;
            seen.local_optimistic_pending = true;
            seen.local_optimistic_at = now;
        } else if seq_advanced && target.action == ACTION_SHOOT {
            if target.local && seen.local_optimistic_pending {
                // Absorb server echo for the optimistic shot we already rendered!
                seen.local_optimistic_pending = false;
            } else {
                fire_now = true;
            }
        }
        state.last_action_seq = target.action_seq;
        state.last_action = target.action;

        if fire_now {
            let muzzle_y = if target.ridden {
                1.48 * state.scale
            } else {
                1.36
            };
            let forward = Quat::from_rotation_y(state.yaw) * Vec3::Z;
            let fallback_origin = state.shown + Vec3::Y * muzzle_y + forward * 0.55;
            let dest = target.aim_at.unwrap_or(fallback_origin + forward * 10.0);
            pending_shots.0.push(PendingShot {
                shooter: entity,
                weapon_id: target.weapon_id,
                dest,
                fallback_origin,
                forward,
                now,
            });
        }

        let previous = seen.hits.insert(entity, state.hits);
        if previous.is_some_and(|hits| hits != state.hits) {
            let at = state.shown + Vec3::Y * 0.6 * state.scale;
            spawn(&mut commands, &assets, Kind::Impact, at, Vec3::ZERO, now);
        }
        let grew = seen
            .scales
            .insert(entity, target.scale)
            .is_some_and(|old| target.scale > old + 0.01);
        if grew {
            spawn(
                &mut commands,
                &assets,
                Kind::Growth,
                state.shown,
                Vec3::ZERO,
                now,
            );
        }
        if target.action == WINDUP && !seen.warned.contains(&entity) {
            if let Some((length, width)) = target.charge {
                for fill in [false, true] {
                    spawn_telegraph(&mut commands, &assets, entity, fill, now, (length, width));
                }
                seen.warned.push(entity);
            }
        }
    }

    update_telegraphs(&mut commands, &avatars, &mut telegraphs, &mut seen, now);

    for (entity, bolt, mut transform) in &mut bolts {
        let t = (now - bolt.born) / bolt.flight_s;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            spawn(
                &mut commands,
                &assets,
                Kind::Impact,
                bolt.end,
                Vec3::ZERO,
                now,
            );
        } else {
            let arc = Vec3::Y * (bolt.arc_m * 4.0 * t * (1.0 - t));
            transform.translation = bolt.start.lerp(bolt.end, t) + arc;
        }
    }
    for (entity, effect, mut transform) in &mut fading {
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
pub(super) fn spawn_from_muzzle_sockets(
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

        // Flintlock muzzle flash & rising frontier powder smoke for firearms!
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
                // Deterministic tight fan spread for Bacamarte de Silex pellets.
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

fn nearest(
    bodies: &[(Entity, (u64, u64), Vec3, String)],
    own: Entity,
    at: Vec3,
) -> Option<(u64, u64)> {
    bodies
        .iter()
        .filter(|body| body.0 != own && body.2.distance(at) <= TARGET_SEARCH_M)
        .min_by(|a, b| a.2.distance(at).total_cmp(&b.2.distance(at)))
        .map(|body| body.1)
}

fn spawn_telegraph(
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

fn update_telegraphs(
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

fn spawn(
    commands: &mut Commands,
    assets: &EffectAssets,
    kind: Kind,
    at: Vec3,
    drift: Vec3,
    now: f32,
) {
    let (mesh, material, flat) = match kind {
        Kind::Order => (&assets.ring, &assets.order, true),
        Kind::Impact => (&assets.burst, &assets.impact, false),
        Kind::Growth => (&assets.ring, &assets.growth, true),
        Kind::MuzzleFlash => (&assets.burst, &assets.muzzle_flash, false),
        Kind::GunSmoke => (&assets.burst, &assets.gun_smoke, false),
    };
    let rotation = if flat {
        Quat::from_rotation_x(-FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    let offset = if flat { Vec3::Y * 0.03 } else { Vec3::ZERO };
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        bevy::light::NotShadowCaster,
        Transform::from_translation(at + offset)
            .with_rotation(rotation)
            .with_scale(Vec3::splat(kind.scale(0.0).max(0.001))),
        Fading {
            born: now,
            kind,
            drift,
        },
    ));
}
