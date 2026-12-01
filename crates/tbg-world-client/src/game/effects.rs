//! Readable action feedback (ADR-0024): the move-order marker, impact
//! bursts on authoritative hits, the Evolution pulse, and attack cues for
//! visible attackers. Presentation only (C022-I03).

use std::{collections::BTreeMap, f32::consts::FRAC_PI_2, time::Duration};

use bevy::prelude::*;

use super::{
    avatar::{AvatarState, AvatarTarget},
    orders::Orders,
};

const RING_SECONDS: f32 = 0.5;
const BURST_SECONDS: f32 = 0.35;
const PULSE_SECONDS: f32 = 1.2;
/// A hit is credited to the nearest other body within this distance.
const ATTACKER_SEARCH_M: f32 = 4.5;

/// Strikes the local player just requested, for the attack animation.
#[derive(Resource, Default)]
pub(super) struct Strikes {
    pub local_started: Option<Duration>,
}

#[derive(Resource)]
pub(super) struct EffectAssets {
    ring: Handle<Mesh>,
    burst: Handle<Mesh>,
}

#[derive(Component)]
pub(super) struct Fading {
    born: f32,
    seconds: f32,
    from: f32,
    to: f32,
    color: Color,
    material: Handle<StandardMaterial>,
}

pub(super) fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.init_resource::<Strikes>();
    commands.insert_resource(EffectAssets {
        ring: meshes.add(Annulus::new(0.42, 0.5)),
        burst: meshes.add(Sphere::new(0.5).mesh().uv(12, 8)),
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EffectAssets>,
    orders: Res<Orders>,
    mut strikes: ResMut<Strikes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut avatars: Query<(Entity, &AvatarTarget, &mut AvatarState)>,
    mut fading: Query<(Entity, &Fading, &mut Transform)>,
    mut seen: Local<Seen>,
) {
    let now = time.elapsed_secs();
    if orders.marker != seen.marker
        && let Some((point, _)) = orders.marker
    {
        let at = Vec3::new(point.x_cm as f32, 0.0, point.z_cm as f32) * 0.01;
        let color = Color::srgba(0.55, 0.98, 0.78, 0.9);
        spawn_fading(
            &mut commands,
            &mut materials,
            &assets.ring,
            at,
            (1.3, 0.35),
            color,
            now,
            RING_SECONDS,
        );
    }
    seen.marker = orders.marker;
    if strikes.local_started.take().is_some()
        && let Some((_, _, mut state)) = avatars.iter_mut().find(|(_, target, _)| target.local)
    {
        state.attack_pending = true;
    }
    let bodies: Vec<(Entity, Vec3, bool, f32)> = avatars
        .iter()
        .map(|(entity, target, state)| (entity, state.shown, target.local, state.scale))
        .collect();
    let mut attackers = Vec::new();
    for (entity, target, state) in &avatars {
        let previous = seen.hits.insert(entity, state.hits);
        if previous.is_some_and(|hits| hits != state.hits) {
            let at = state.shown + Vec3::Y * 0.6 * state.scale;
            let color = Color::srgba(1.0, 0.86, 0.55, 0.85);
            spawn_fading(
                &mut commands,
                &mut materials,
                &assets.burst,
                at,
                (0.25, 0.9),
                color,
                now,
                BURST_SECONDS,
            );
            attackers.extend(attacker(
                &bodies,
                entity,
                state.shown,
                seen.local_strike_at,
                now,
            ));
        }
        let grew = seen
            .scales
            .insert(entity, target.scale)
            .is_some_and(|old| target.scale > old + 0.01);
        if grew {
            let color = Color::srgba(1.0, 0.78, 0.30, 0.9);
            spawn_fading(
                &mut commands,
                &mut materials,
                &assets.ring,
                state.shown + Vec3::Y * 0.03,
                (0.6, 3.2),
                color,
                now,
                PULSE_SECONDS,
            );
        }
    }
    if avatars
        .iter()
        .any(|(_, target, state)| target.local && state.attack_pending)
    {
        seen.local_strike_at = now;
    }
    for entity in attackers {
        if let Ok((_, _, mut state)) = avatars.get_mut(entity) {
            state.attack_pending = true;
        }
    }
    animate(&mut commands, &mut materials, &mut fading, now);
}

#[derive(Default)]
pub(super) struct Seen {
    marker: Option<(tbg_world_core::Position, Duration)>,
    hits: BTreeMap<Entity, u32>,
    scales: BTreeMap<Entity, f32>,
    local_strike_at: f32,
}

/// The nearest other body credited with a hit; the local player's own
/// strikes already animate when requested.
fn attacker(
    bodies: &[(Entity, Vec3, bool, f32)],
    hit: Entity,
    at: Vec3,
    local_strike_at: f32,
    now: f32,
) -> Option<Entity> {
    let (entity, _, local, _) = bodies
        .iter()
        .filter(|(entity, position, _, scale)| {
            *entity != hit && position.distance(at) <= ATTACKER_SEARCH_M * scale.max(1.0)
        })
        .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))?;
    (!(*local && now - local_strike_at < 0.8)).then_some(*entity)
}

#[allow(clippy::too_many_arguments)]
fn spawn_fading(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    mesh: &Handle<Mesh>,
    at: Vec3,
    (from, to): (f32, f32),
    color: Color,
    now: f32,
    seconds: f32,
) {
    let material = materials.add(StandardMaterial {
        base_color: color,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_translation(at + Vec3::Y * 0.02)
            .with_rotation(flat)
            .with_scale(Vec3::splat(from)),
        Fading {
            born: now,
            seconds,
            from,
            to,
            color,
            material,
        },
    ));
}

fn animate(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    fading: &mut Query<(Entity, &Fading, &mut Transform)>,
    now: f32,
) {
    for (entity, effect, mut transform) in fading.iter_mut() {
        let t = ((now - effect.born) / effect.seconds).clamp(0.0, 1.0);
        if t >= 1.0 {
            materials.remove(&effect.material);
            commands.entity(entity).despawn();
            continue;
        }
        let eased = 1.0 - (1.0 - t).powi(3);
        transform.scale = Vec3::splat(effect.from + (effect.to - effect.from) * eased);
        if let Some(mut material) = materials.get_mut(&effect.material) {
            material.base_color = effect.color.with_alpha(effect.color.alpha() * (1.0 - t));
        }
    }
}
