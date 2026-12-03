//! Fixed reusable flight, flash, spark and powder slots shared by visible combatants.

use super::{
    assets::EffectAssets,
    plume::{Vapor, VaporSurface},
};
use crate::game::mount_profile::weapon_profile;
use bevy::{light::NotShadowCaster, prelude::*};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Overlapping effects cycle out the oldest cosmetic slot when crowd fire saturates a lane.
pub(super) struct Ring<T> {
    slots: Vec<T>,
    next: AtomicUsize,
}

impl<T> Ring<T> {
    fn new(count: usize, mut make: impl FnMut() -> T) -> Self {
        Self {
            slots: (0..count).map(|_| make()).collect(),
            next: AtomicUsize::new(0),
        }
    }

    pub fn take(&self) -> &T {
        &self.slots[self.next.fetch_add(1, Ordering::Relaxed) % self.slots.len()]
    }
}

pub(super) struct Powder {
    pub wisps: [Entity; 4],
    pub material: Handle<Vapor>,
}

#[derive(Clone, Copy)]
pub(super) struct Assembly<const N: usize> {
    pub root: Entity,
    pub parts: [(Entity, Transform); N],
}

impl<const N: usize> Assembly<N> {
    /// Socket launches are issued after Bevy's transform propagation.
    pub fn place(&self, commands: &mut Commands, transform: Transform) {
        let world = GlobalTransform::from(transform);
        commands
            .entity(self.root)
            .insert((transform, world, Visibility::Inherited));
        for (child, local) in &self.parts {
            commands.entity(*child).insert(world.mul_transform(*local));
        }
    }
}

#[derive(Resource)]
pub(in crate::game) struct EffectPool {
    pub(super) flecks: Ring<Entity>,
    pub(super) flashes: Ring<Assembly<4>>,
    pub(super) powder: Ring<Powder>,
    pub(super) projectiles: [Ring<Assembly<1>>; crate::game::mount_profile::WEAPONS.len()],
}

impl EffectPool {
    pub(super) fn build(
        commands: &mut Commands,
        assets: &EffectAssets,
        vapor: &mut Assets<Vapor>,
    ) -> Self {
        let flecks = Ring::new(64, || {
            commands
                .spawn((
                    Mesh3d(assets.streak.clone()),
                    MeshMaterial3d(assets.amber.clone()),
                    NotShadowCaster,
                    Visibility::Hidden,
                    Transform::default(),
                ))
                .id()
        });
        let flashes = Ring::new(6, || {
            let root = commands
                .spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.61, 0.26),
                        intensity: 0.0,
                        range: 3.1,
                        radius: 0.06,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Visibility::Hidden,
                    Transform::default(),
                ))
                .id();
            let parts = std::array::from_fn(|i| {
                let angle = i as f32 * 2.399_963;
                let bend = if i == 0 { 0.0 } else { 0.18 };
                let ray = Vec3::new(bend * angle.cos(), bend * angle.sin(), 1.0).normalize();
                let len = 1.0 / (1.0 + 0.19 * i as f32);
                let width = 0.18 / (1.0 + 0.20 * i as f32);
                let local = Transform::from_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, ray))
                    .with_scale(Vec3::new(width, width, len));
                let entity = commands
                    .spawn((
                        Mesh3d(assets.flare.clone()),
                        MeshMaterial3d(if i == 0 {
                            assets.core.clone()
                        } else {
                            assets.amber.clone()
                        }),
                        NotShadowCaster,
                        local,
                        ChildOf(root),
                    ))
                    .id();
                (entity, local)
            });
            Assembly { root, parts }
        });
        let powder = Ring::new(8, || {
            let material = vapor.add(Vapor {
                base: StandardMaterial {
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    unlit: true,
                    ..default()
                },
                extension: VaporSurface::default(),
            });
            let wisps = std::array::from_fn(|_| {
                commands
                    .spawn((
                        Mesh3d(assets.sheet.clone()),
                        MeshMaterial3d(material.clone()),
                        NotShadowCaster,
                        Visibility::Hidden,
                        Transform::default(),
                    ))
                    .id()
            });
            Powder { wisps, material }
        });
        let projectiles = std::array::from_fn(|slot| {
            let profile = weapon_profile(slot as u8);
            // One pooled projectile per shot in flight; a weapon added later gets a small pool.
            let size = match slot {
                0 => 10,
                1 => 22,
                2 => 12,
                3 => 8,
                4 | 6 => 9,
                _ => 5,
            };
            let shaft = super::fires_shaft(slot as u8);
            Ring::new(size, || {
                let mut projectile =
                    commands.spawn((Visibility::Hidden, Transform::default(), NotShadowCaster));
                if shaft {
                    projectile.insert((
                        Mesh3d(if super::fires_arrow(slot as u8) {
                            assets.arrow.clone()
                        } else {
                            assets.bolt.clone()
                        }),
                        MeshMaterial3d(assets.shaft.clone()),
                    ));
                }
                let root = projectile.id();
                let (material, size, offset) = if shaft {
                    (&assets.air, Vec3::new(0.012, 0.012, 0.43), 0.36)
                } else {
                    (&assets.tracer[slot], profile.projectile_size, 0.0)
                };
                let local = Transform::from_translation(Vec3::Z * offset).with_scale(size);
                let trail = commands
                    .spawn((
                        Mesh3d(assets.streak.clone()),
                        MeshMaterial3d(material.clone()),
                        NotShadowCaster,
                        local,
                        ChildOf(root),
                    ))
                    .id();
                Assembly {
                    root,
                    parts: [(trail, local)],
                }
            })
        });
        Self {
            flecks,
            flashes,
            powder,
            projectiles,
        }
    }
}
