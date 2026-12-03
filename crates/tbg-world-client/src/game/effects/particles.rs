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
    socket: Entity,
    assembly: super::pool::Assembly<4>,
    offset_x: f32,
    intensity: f32,
    length: f32,
    born: f32,
    life: f32,
}

/// Lateral barrel offset (m) and delay (s) of each release in one confirmed shot.
/// The double pistol fires its second barrel a moment after the first.
pub(super) fn bursts(weapon: u8) -> &'static [(f32, f32)] {
    if weapon == 3 {
        &[(-0.016, 0.), (0.016, 0.048)]
    } else {
        &[(0., 0.)]
    }
}

pub(super) fn muzzle(
    commands: &mut Commands,
    pool: &EffectPool,
    assets: &EffectAssets,
    socket: (Entity, GlobalTransform),
    at: Vec3,
    dir: Vec3,
    weapon: u8,
    now: f32,
) {
    let (length, life, intensity, sparks) = match weapon {
        1 => (0.50, 0.065, 16_000., 7),
        3 => (0.195, 0.040, 7_500., 2),
        5 => (0.81, 0.075, 24_000., 9),
        _ => (0.39, 0.050, 16_000., 4),
    };
    for &(offset_x, delay) in bursts(weapon) {
        let mut tf = socket.1.compute_transform();
        tf.translation = socket.1.transform_point(Vec3::X * offset_x);
        tf.scale = Vec3::splat(length);
        let flash = pool.flashes.take();
        flash.place(commands, tf);
        commands.entity(flash.root).insert(BurstLight {
            socket: socket.0,
            assembly: *flash,
            offset_x,
            length,
            intensity,
            born: now + delay,
            life,
        });
        if delay > 0.0 {
            commands.entity(flash.root).insert(Visibility::Hidden);
        }
    }
    spray(commands, pool, assets, at, dir, true, sparks, now);
    if weapon == 5 {
        for offset in [-0.05, 0.035] {
            let ray = (dir + Vec3::Y * offset).normalize();
            streak(
                commands,
                pool,
                &assets.streak,
                &assets.core,
                at,
                ray,
                Vec3::new(0.012, 0.012, 0.34),
                ray * 5.2,
                -3.0,
                now,
                0.14,
            );
        }
    }
}

pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    mut flecks: Query<(Entity, &Fleck, &mut Transform), Without<BurstLight>>,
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
}
/// Read sockets after animation, hand IK and propagation, including sudden turns between snapshots.
pub(super) fn follow_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut globals: Query<&mut GlobalTransform>,
    mut lights: Query<(
        Entity,
        &BurstLight,
        &mut PointLight,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let now = time.elapsed_secs();
    for (entity, burst, mut light, mut local, mut visibility) in &mut lights {
        let t = (now - burst.born) / burst.life;
        if t < 0.0 {
            light.intensity = 0.0;
            continue;
        }
        let socket = globals.get(burst.socket).copied();
        if t >= 1.0 || socket.is_err() {
            light.intensity = 0.0;
            *visibility = Visibility::Hidden;
            commands.entity(entity).remove::<BurstLight>();
        } else if let Ok(socket) = socket {
            let tf = Transform::from_translation(socket.transform_point(Vec3::X * burst.offset_x))
                .with_rotation(socket.rotation())
                .with_scale(Vec3::splat(burst.length * (1.0 - t * t).max(0.001)));
            light.intensity = burst.intensity * (1.0 - t).powi(2);
            *local = tf;
            visibility.set_if_neq(Visibility::Inherited);
            // Propagation already ran. Keep all four meshes at the current socket for this render.
            let world = GlobalTransform::from(tf);
            if let Ok(mut root) = globals.get_mut(entity) {
                *root = world;
            }
            for &(child, rest) in &burst.assembly.parts {
                if let Ok(mut transform) = globals.get_mut(child) {
                    *transform = world.mul_transform(rest);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn delayed_flash_tracks_the_socket_and_releases_the_pool_slot() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, follow_flashes);
        let origin = Transform::from_xyz(3.0, 1.0, 8.0).with_rotation(Quat::from_rotation_y(0.8));
        let socket = app.world_mut().spawn(GlobalTransform::from(origin)).id();
        let root = app
            .world_mut()
            .spawn((
                Transform::IDENTITY,
                PointLight::default(),
                Visibility::Hidden,
            ))
            .id();
        let parts = std::array::from_fn(|i| {
            let rest = Transform::from_xyz(0.04 * i as f32, 0.1, 0.3);
            (app.world_mut().spawn((rest, ChildOf(root))).id(), rest)
        });
        app.world_mut().entity_mut(root).insert(BurstLight {
            socket,
            assembly: super::super::pool::Assembly { root, parts },
            offset_x: 0.035,
            length: 0.5,
            intensity: 350.0,
            born: 0.1,
            life: 0.2,
        });

        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(root).unwrap(),
            Visibility::Hidden
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(150));
        app.update();
        let root_world = *app.world().get::<GlobalTransform>(root).unwrap();
        let expected = origin.transform_point(Vec3::X * 0.035);
        assert!(root_world.translation().distance(expected) < 1e-6);
        assert_eq!(
            *app.world().get::<Visibility>(root).unwrap(),
            Visibility::Inherited
        );
        for (child, rest) in parts {
            let child_world = app.world().get::<GlobalTransform>(child).unwrap();
            assert_eq!(*child_world, root_world.mul_transform(rest));
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(200));
        app.update();
        assert_eq!(app.world().get::<PointLight>(root).unwrap().intensity, 0.0);
        assert_eq!(
            *app.world().get::<Visibility>(root).unwrap(),
            Visibility::Hidden
        );
        assert!(app.world().get::<BurstLight>(root).is_none());
        assert!(
            parts
                .iter()
                .all(|(child, _)| app.world().get::<GlobalTransform>(*child).is_some())
        );
    }
}
