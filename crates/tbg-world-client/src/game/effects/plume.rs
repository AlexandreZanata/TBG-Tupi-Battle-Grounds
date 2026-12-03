//! Camera-facing layers of rolling powder vapor with closed-form jet drag and buoyancy.

use super::pool::EffectPool;
use crate::game::scene::WorldCamera;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub(in crate::game) type Vapor = ExtendedMaterial<StandardMaterial, VaporSurface>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::game) struct VaporSurface {
    // Wrapped GPU birth time, lifetime, seed and GPU clock period.
    #[uniform(100)]
    timing: Vec4,
}

impl VaporSurface {
    pub(in crate::game) fn born(time: &Time, life: f32, seed: f32) -> Self {
        Self {
            timing: Vec4::new(
                time.elapsed_secs_wrapped(),
                life,
                seed,
                time.wrap_period().as_secs_f32(),
            ),
        }
    }
}

impl MaterialExtension for VaporSurface {
    fn fragment_shader() -> ShaderRef {
        "shaders/powder_wisp.wesl".into()
    }
}

#[derive(Component)]
pub(super) struct Wisp {
    born: f32,
    life: f32,
    origin: Vec3,
    velocity: Vec3,
    curl: Vec3,
    seed: f32,
    radius: f32,
}

pub(super) fn emit(
    commands: &mut Commands,
    pool: &EffectPool,
    materials: &mut Assets<Vapor>,
    time: &Time,
    at: Vec3,
    dir: Vec3,
    weapon: u8,
    view_rotation: Quat,
) {
    let side = dir.any_orthonormal_vector();
    let up = dir.cross(side);
    let now = time.elapsed_secs();
    let (life, count, radius) = match weapon {
        1 => (0.53, 4, 1.0),
        3 => (0.24, 1, 0.46),
        5 => (0.68, 4, 1.30),
        _ => (0.40, 3, 1.0),
    };
    let slot = pool.powder.take();
    if let Some(mut material) = materials.get_mut(&slot.material) {
        material.extension = VaporSurface::born(time, life, (now * 3.81).rem_euclid(19.0));
    }
    for (i, entity) in slot.wisps.iter().copied().enumerate() {
        if i >= count {
            commands
                .entity(entity)
                .remove::<Wisp>()
                .insert(Visibility::Hidden);
            continue;
        }
        let seed = i as f32 * 2.39 + (now * 0.81).rem_euclid(6.0);
        let curl = side * seed.cos() + up * seed.sin();
        let origin = at + dir * (0.10 + 0.055 * i as f32) + curl * 0.026;
        commands.entity(entity).insert((
            Visibility::Inherited,
            Transform::from_translation(origin)
                .with_rotation(view_rotation * Quat::from_rotation_z(seed))
                .with_scale(Vec3::splat(0.095)),
            Wisp {
                born: now,
                life,
                origin,
                velocity: dir * (2.15 + i as f32 * 0.38) + curl * 0.32,
                curl,
                seed,
                radius,
            },
        ));
    }
}

pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    mut wisps: Query<(Entity, &Wisp, &mut Transform)>,
) {
    let view = camera
        .single()
        .map(GlobalTransform::rotation)
        .unwrap_or(Quat::IDENTITY);
    for (entity, w, mut tf) in &mut wisps {
        let age = (time.elapsed_secs() - w.born).max(0.0);
        let t = age / w.life;
        if t >= 1.0 {
            commands
                .entity(entity)
                .remove::<Wisp>()
                .insert(Visibility::Hidden);
            continue;
        }
        let drift = (1.0 - (-4.5 * age).exp()) / 4.5;
        tf.translation = w.origin
            + w.velocity * drift
            + Vec3::Y * (0.23 * t * t)
            + w.curl * (0.066 * (t * 4.0 + w.seed).sin() * t);
        tf.rotation = view * Quat::from_rotation_z(w.seed + age * w.seed.cos() * 1.25);
        let spread = (0.095 + 0.40 * t.sqrt()) * w.radius;
        tf.scale = Vec3::new(spread * (1.1 + w.seed.cos() * 0.18), spread * 0.79, 1.0);
    }
}
