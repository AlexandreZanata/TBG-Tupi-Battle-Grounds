//! Readable action feedback (ADR-0024): the move-order marker, impact
//! bursts on authoritative hits, the Evolution pulse, and attack cues for
//! visible attackers. Presentation only (C022-I03).
//!
//! Effects share one material per kind and animate only their scale, so a
//! busy fight creates no materials and uploads nothing per frame (PERF).

use std::{collections::BTreeMap, f32::consts::FRAC_PI_2, time::Duration};

use bevy::prelude::*;

use super::{
    avatar::{AvatarState, AvatarTarget},
    orders::Orders,
    scene::Pooled,
};

/// A hit is credited to the nearest other body within this distance.
const ATTACKER_SEARCH_M: f32 = 4.5;

/// Strikes the local player just requested, for the attack animation.
#[derive(Resource, Default)]
pub(super) struct Strikes {
    pub local_started: Option<Duration>,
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
    order: Handle<StandardMaterial>,
    impact: Handle<StandardMaterial>,
    growth: Handle<StandardMaterial>,
}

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
    let (order, impact, growth) = (
        glow(Color::srgba(0.55, 0.98, 0.78, 0.85)),
        glow(Color::srgba(1.0, 0.86, 0.55, 0.7)),
        glow(Color::srgba(1.0, 0.78, 0.30, 0.8)),
    );
    commands.init_resource::<Strikes>();
    commands.insert_resource(EffectAssets {
        ring: meshes.add(Annulus::new(0.42, 0.5)),
        burst: meshes.add(Sphere::new(0.5).mesh().uv(12, 8)),
        order,
        impact,
        growth,
    });
}

#[derive(Default)]
pub(super) struct Seen {
    marker: Option<(tbg_world_core::Position, Duration)>,
    hits: BTreeMap<Entity, u32>,
    scales: BTreeMap<Entity, f32>,
    local_strike_at: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EffectAssets>,
    orders: Res<Orders>,
    mut strikes: ResMut<Strikes>,
    mut avatars: Query<(Entity, &AvatarTarget, &mut AvatarState), Without<Pooled>>,
    mut fading: Query<(Entity, &Fading, &mut Transform)>,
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
    if strikes.local_started.take().is_some()
        && let Some((_, _, mut state)) = avatars.iter_mut().find(|(_, target, _)| target.local)
    {
        state.attack_pending = true;
        seen.local_strike_at = now;
    }
    let bodies: Vec<(Entity, Vec3, bool, f32)> = avatars
        .iter()
        .map(|(entity, target, state)| (entity, state.shown, target.local, state.scale))
        .collect();
    // Forget bodies that left the view, so the bookkeeping stays bounded.
    seen.hits
        .retain(|entity, _| bodies.iter().any(|body| body.0 == *entity));
    seen.scales
        .retain(|entity, _| bodies.iter().any(|body| body.0 == *entity));
    let mut attackers = Vec::new();
    for (entity, target, state) in &avatars {
        let previous = seen.hits.insert(entity, state.hits);
        if previous.is_some_and(|hits| hits != state.hits) {
            let at = state.shown + Vec3::Y * 0.6 * state.scale;
            spawn(&mut commands, &assets, Kind::Impact, at, now);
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
            spawn(&mut commands, &assets, Kind::Growth, state.shown, now);
        }
    }
    for entity in attackers {
        if let Ok((_, _, mut state)) = avatars.get_mut(entity) {
            state.attack_pending = true;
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
