//! Readable action feedback (ADR-0024): the move-order marker, impact
//! bursts on authoritative hits, the Evolution pulse, and attack cues for
//! visible attackers. Presentation only (C022-I03).
//!
//! Effects share one material per kind and animate only their scale, so a
//! busy fight creates no materials and uploads nothing per frame (PERF).

use std::{collections::BTreeMap, f32::consts::FRAC_PI_2, time::Duration};

use bevy::prelude::*;

use super::{
    attack_style::strike_state,
    avatar::{AvatarState, AvatarTarget},
    bodies::Bodies,
    orders::{Order, Orders},
    scene::Pooled,
    sync::ACTION_SHOOT,
};
use crate::assets::{AnimationBinding, AssetInstance};

/// A strike is aimed at the nearest other body within this distance.
const TARGET_SEARCH_M: f32 = 5.0;
/// The server echoes the local player's own strike or shot; it already animates.
const OWN_STRIKE_ECHO_S: f32 = 0.6;
const STRIKE: u8 = 1;
const WINDUP: u8 = 2;
/// Besta Tupi bolt flight speed (meters per second, ADR-0028).
const BOLT_SPEED_MPS: f32 = 26.0;

/// Strikes and shots the local player just requested, for immediate animation and bolt flight.
#[derive(Resource, Default)]
pub(super) struct Strikes {
    pub local_started: Option<Duration>,
    pub local_shot: Option<Duration>,
}

#[derive(Clone, Copy)]
enum Kind {
    /// Shrinks onto the ordered ground point.
    Order,
    /// Swells and collapses at the struck body.
    Impact,
    /// Expands around a body that reached a larger form.
    Growth,
}

impl Kind {
    const fn seconds(self) -> f32 {
        match self {
            Self::Order => 0.5,
            Self::Impact => 0.32,
            Self::Growth => 1.1,
        }
    }

    /// Scale over normalized time; zero at the end so nothing pops.
    fn scale(self, t: f32) -> f32 {
        let eased = 1.0 - (1.0 - t).powi(3);
        match self {
            Self::Order => 1.3 - 1.3 * eased,
            Self::Impact => 0.9 * (std::f32::consts::PI * t).sin(),
            Self::Growth => (0.6 + 2.6 * eased) * (1.0 - t * t * t),
        }
    }
}

#[derive(Resource)]
pub(super) struct EffectAssets {
    ring: Handle<Mesh>,
    burst: Handle<Mesh>,
    strip: Handle<Mesh>,
    bolt: Handle<Mesh>,
    order: Handle<StandardMaterial>,
    impact: Handle<StandardMaterial>,
    growth: Handle<StandardMaterial>,
    warning: Handle<StandardMaterial>,
    warning_fill: Handle<StandardMaterial>,
    bolt_material: Handle<StandardMaterial>,
}

/// A visible Besta Tupi bolt flying from shooter to target (ADR-0028).
#[derive(Component)]
pub(super) struct Bolt {
    start: Vec3,
    end: Vec3,
    born: f32,
    flight_s: f32,
}

/// The ground telegraph of one charge windup: an outline and a fill that
/// grows toward the outline until the charge starts.
#[derive(Component)]
pub(super) struct Telegraph {
    owner: Entity,
    fill: bool,
    born: f32,
}

/// The windup lasts 16 ticks (0.8 s) in the preview catalog; the fill
/// reaches the end of the strip in that time.
const WINDUP_SECONDS: f32 = 0.8;

#[derive(Component)]
pub(super) struct Fading {
    born: f32,
    kind: Kind,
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
    let (order, impact, growth, warning, warning_fill) = (
        glow(Color::srgba(0.55, 0.98, 0.78, 0.85)),
        glow(Color::srgba(1.0, 0.86, 0.55, 0.7)),
        glow(Color::srgba(1.0, 0.78, 0.30, 0.8)),
        glow(Color::srgba(0.95, 0.25, 0.12, 0.28)),
        glow(Color::srgba(1.0, 0.42, 0.18, 0.55)),
    );
    let bolt_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.92, 0.78, 0.48),
        emissive: LinearRgba::rgb(0.85, 0.58, 0.22),
        perceptual_roughness: 0.42,
        metallic: 0.35,
        ..default()
    });
    commands.init_resource::<Strikes>();
    commands.insert_resource(EffectAssets {
        ring: meshes.add(Annulus::new(0.42, 0.5)),
        burst: meshes.add(Sphere::new(0.5).mesh().uv(12, 8)),
        // A unit strip from z = 0 to z = 1, scaled to the charge's length.
        strip: meshes.add(
            Plane3d::default()
                .mesh()
                .size(1.0, 1.0)
                .build()
                .translated_by(Vec3::new(0.0, 0.0, 0.5)),
        ),
        // Slender wooden shaft + broadhead silhouette oriented along -Z (for looking_at).
        bolt: meshes.add(Cuboid::new(0.028, 0.028, 0.52)),
        order,
        impact,
        growth,
        warning,
        warning_fill,
        bolt_material,
    });
}

#[derive(Default)]
pub(super) struct Seen {
    marker: Option<(tbg_world_core::Position, Duration)>,
    hits: BTreeMap<Entity, u32>,
    scales: BTreeMap<Entity, f32>,
    local_strike_at: f32,
    local_shot_at: f32,
    /// Owners whose windup already has a telegraph.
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
    if orders.marker != seen.marker
        && let Some((point, _)) = orders.marker
    {
        let at = Vec3::new(point.x_cm as f32, 0.0, point.z_cm as f32) * 0.01;
        spawn(&mut commands, &assets, Kind::Order, at, now);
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
    if local_shot {
        seen.local_shot_at = now;
    }
    let engaged = match orders.order {
        Order::Engage(key) => Some(key),
        _ => None,
    };
    for (entity, target, mut state, instance, binding) in &mut avatars {
        // Strikes start when requested locally or on the server's strike edge.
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
        // ADR-0028: spawn a visible flying Besta Tupi bolt on local shot or server Shoot edge.
        let shot_echo = target.local && now - seen.local_shot_at < OWN_STRIKE_ECHO_S;
        let shot_rising =
            target.action == ACTION_SHOOT && state.last_action != ACTION_SHOOT && !shot_echo;
        if (target.local && local_shot) || shot_rising {
            let muzzle_y = if target.ridden {
                1.48 * state.scale
            } else {
                1.36
            };
            let forward = Quat::from_rotation_y(state.yaw) * Vec3::Z;
            let origin = state.shown + Vec3::Y * muzzle_y;
            let dest = target.aim_at.unwrap_or(origin + forward * 9.0);
            let dir = (dest - origin).normalize_or(forward);
            spawn_bolt(&mut commands, &assets, origin + dir * 0.55, dest, now);
        }
        state.last_action = target.action;
        let previous = seen.hits.insert(entity, state.hits);
        if previous.is_some_and(|hits| hits != state.hits) {
            let at = state.shown + Vec3::Y * 0.6 * state.scale;
            spawn(&mut commands, &assets, Kind::Impact, at, now);
        }
        let grew = seen
            .scales
            .insert(entity, target.scale)
            .is_some_and(|old| target.scale > old + 0.01);
        if grew {
            spawn(&mut commands, &assets, Kind::Growth, state.shown, now);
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
            spawn(&mut commands, &assets, Kind::Impact, bolt.end, now);
        } else {
            // Subtle ballistic arc (6 cm peak) makes the bolt read clearly in flight.
            let arc = Vec3::Y * (0.06 * 4.0 * t * (1.0 - t));
            transform.translation = bolt.start.lerp(bolt.end, t) + arc;
        }
    }
    for (entity, effect, mut transform) in &mut fading {
        let t = (now - effect.born) / effect.kind.seconds();
        if t >= 1.0 {
            commands.entity(entity).despawn();
        } else {
            transform.scale = Vec3::splat(effect.kind.scale(t).max(0.001));
        }
    }
}

/// The nearest other visible body, if close enough to be the strike's target.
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

/// Keep each telegraph in front of its owner along the owner's heading;
/// remove it when the windup ends.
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

fn spawn_bolt(commands: &mut Commands, assets: &EffectAssets, start: Vec3, end: Vec3, now: f32) {
    let dist = start.distance(end);
    let flight_s = (dist / BOLT_SPEED_MPS).clamp(0.06, 0.55);
    let transform = Transform::from_translation(start).looking_at(end, Vec3::Y);
    commands.spawn((
        Mesh3d(assets.bolt.clone()),
        MeshMaterial3d(assets.bolt_material.clone()),
        bevy::light::NotShadowCaster,
        transform,
        Bolt {
            start,
            end,
            born: now,
            flight_s,
        },
    ));
}

fn spawn(commands: &mut Commands, assets: &EffectAssets, kind: Kind, at: Vec3, now: f32) {
    let (mesh, material, flat) = match kind {
        Kind::Order => (&assets.ring, &assets.order, true),
        Kind::Impact => (&assets.burst, &assets.impact, false),
        Kind::Growth => (&assets.ring, &assets.growth, true),
    };
    let rotation = if flat {
        Quat::from_rotation_x(-FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        bevy::light::NotShadowCaster,
        Transform::from_translation(at + Vec3::Y * 0.03)
            .with_rotation(rotation)
            .with_scale(Vec3::splat(kind.scale(0.0).max(0.001))),
        Fading { born: now, kind },
    ));
}
