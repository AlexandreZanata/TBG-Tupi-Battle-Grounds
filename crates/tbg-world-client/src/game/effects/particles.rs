//! Short-lived directional sparks, dust splinters, air ribbons and muzzle lighting.

use super::{assets::EffectAssets, pool::EffectPool};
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
    pool: &EffectPool,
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
    commands.entity(*pool.flecks.take()).insert((
        Visibility::Inherited,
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
    pool: &EffectPool,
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
            pool,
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
    socket: Option<Entity>,
    length: f32,
    born: f32,
    life: f32,
}

pub(super) fn muzzle(
    commands: &mut Commands,
    pool: &EffectPool,
    assets: &EffectAssets,
    socket: Option<(Entity, GlobalTransform)>,
    at: Vec3,
    dir: Vec3,
    heavy: bool,
    now: f32,
) {
    let length = if heavy { 0.50 } else { 0.39 };
    let life = if heavy { 0.065 } else { 0.050 };
    let fallback =
        Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Z, dir));
    let world = socket.map_or_else(|| GlobalTransform::from(fallback), |(_, tf)| tf);
    let mut transform = world.compute_transform();
    transform.scale = Vec3::splat(length);
    let flash = pool.flashes.take();
    flash.place(commands, transform);
    commands.entity(flash.root).insert(BurstLight {
        socket: socket.map(|(node, _)| node),
        length,
        born: now,
        life,
    });
    spray(
        commands,
        pool,
        assets,
        at,
        dir,
        true,
        if heavy { 7 } else { 4 },
        now,
    );
}

pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    mut flecks: Query<(Entity, &Fleck, &mut Transform), Without<BurstLight>>,
    sockets: Query<&GlobalTransform>,
    mut lights: Query<(Entity, &BurstLight, &mut PointLight, &mut Transform), Without<Fleck>>,
) {
    let now = time.elapsed_secs();
    for (entity, p, mut tf) in &mut flecks {
        let age = (now - p.born).max(0.0);
        let t = age / p.life;
        if t >= 1.0 {
            commands
                .entity(entity)
                .remove::<Fleck>()
                .insert(Visibility::Hidden);
            continue;
        }
        tf.translation = p.origin + p.velocity * age + Vec3::Y * (0.5 * p.gravity * age * age);
        let velocity = p.velocity + Vec3::Y * p.gravity * age;
        if let Some(dir) = velocity.try_normalize() {
            tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
        }
        tf.scale = p.size * (1.0 - t * t);
    }
    for (entity, burst, mut light, mut tf) in &mut lights {
        let t = (now - burst.born) / burst.life;
        if t >= 1.0 {
            light.intensity = 0.0;
            commands
                .entity(entity)
                .remove::<BurstLight>()
                .insert(Visibility::Hidden);
        } else {
            if let Some(socket) = burst.socket.and_then(|node| sockets.get(node).ok()) {
                tf.translation = socket.translation();
                tf.rotation = socket.rotation();
            }
            light.intensity = 16_000.0 * (1.0 - t).powi(2);
            tf.scale = Vec3::splat(burst.length * (1.0 - t * t).max(0.001));
        }
    }
}
