//! Short-lived directional sparks, dust splinters, air ribbons and muzzle lighting.

use super::assets::EffectAssets;
use bevy::{light::NotShadowCaster, prelude::*};

#[derive(Component)]
pub(super) struct Fleck {
    origin: Vec3,
    velocity: Vec3,
    gravity: f32,
    size: Vec3,
    born: f32,
    life: f32,
}

pub(super) fn streak(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    at: Vec3,
    dir: Vec3,
    size: Vec3,
    velocity: Vec3,
    gravity: f32,
    born: f32,
    life: f32,
) {
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        NotShadowCaster,
        Transform::from_translation(at)
            .with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, dir))
            .with_scale(size),
        Fleck {
            origin: at,
            size,
            velocity,
            gravity,
            born,
            life,
        },
    ));
}

/// A stable angular sequence prevents a random generator or an emitter allocation per hit.
pub(super) fn spray(
    commands: &mut Commands,
    assets: &EffectAssets,
    at: Vec3,
    axis: Vec3,
    hot: bool,
    count: usize,
    now: f32,
) {
    let side = axis.any_orthonormal_vector();
    let up = side.cross(axis);
    for i in 0..count {
        let angle = i as f32 * 2.399_963 + now * 5.7;
        let spur = side * angle.cos() + up * angle.sin();
        let speed = 1.3 + (i % 4) as f32 * 0.68;
        let dir = (axis + spur * (0.34 + 0.09 * i as f32) + Vec3::Y * 0.3).normalize_or(axis);
        let material = if hot { &assets.amber } else { &assets.dust };
        let size = if hot {
            Vec3::new(0.017, 0.017, 0.15)
        } else {
            Vec3::new(0.030, 0.020, 0.081)
        };
        streak(
            commands,
            &assets.streak,
            material,
            at,
            dir,
            size,
            dir * speed,
            -6.8,
            now,
            0.17 + (i % 4) as f32 * 0.035,
        );
    }
}

#[derive(Component)]
pub(super) struct BurstLight {
    born: f32,
    life: f32,
}

pub(super) fn muzzle(
    commands: &mut Commands,
    assets: &EffectAssets,
    at: Vec3,
    dir: Vec3,
    heavy: bool,
    now: f32,
) {
    let side = dir.any_orthonormal_vector();
    let up = dir.cross(side);
    let length = if heavy { 0.54 } else { 0.40 };
    let life = if heavy { 0.065 } else { 0.050 };
    for i in 0..4 {
        let angle = i as f32 * 2.399_963 + now;
        let bend = if i == 0 { 0.0 } else { 0.22 };
        let ray = (dir + bend * (side * angle.cos() + up * angle.sin())).normalize_or(dir);
        let len = length / (1.0 + 0.19 * i as f32);
        let width = 0.080 / (1.0 + 0.20 * i as f32);
        streak(
            commands,
            &assets.streak,
            if i == 0 { &assets.core } else { &assets.amber },
            at + ray * len * 0.66,
            ray,
            Vec3::new(width, width, len),
            Vec3::ZERO,
            0.0,
            now,
            life,
        );
    }
    spray(
        commands,
        assets,
        at,
        dir,
        true,
        if heavy { 7 } else { 4 },
        now,
    );
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.61, 0.26),
            intensity: 16_000.0,
            range: 3.1,
            radius: 0.06,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(at + dir * 0.09),
        BurstLight { born: now, life },
    ));
}

pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    mut flecks: Query<(Entity, &Fleck, &mut Transform)>,
    mut lights: Query<(Entity, &BurstLight, &mut PointLight)>,
) {
    let now = time.elapsed_secs();
    for (entity, p, mut tf) in &mut flecks {
        let age = (now - p.born).max(0.0);
        let t = age / p.life;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        tf.translation = p.origin + p.velocity * age + Vec3::Y * (0.5 * p.gravity * age * age);
        let velocity = p.velocity + Vec3::Y * p.gravity * age;
        if let Some(dir) = velocity.try_normalize() {
            tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
        }
        tf.scale = p.size * (1.0 - t * t);
    }
    for (entity, burst, mut light) in &mut lights {
        let t = (now - burst.born) / burst.life;
        if t >= 1.0 {
            commands.entity(entity).despawn();
        } else {
            light.intensity = 16_000.0 * (1.0 - t).powi(2);
        }
    }
}
