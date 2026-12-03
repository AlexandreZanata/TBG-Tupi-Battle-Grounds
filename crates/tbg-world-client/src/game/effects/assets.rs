//! Shared marker, projectile, and particle assets for transient world feedback.

use super::geometry;
use crate::game::mount_profile::weapon_profile;
use bevy::prelude::*;

#[derive(Resource)]
pub(in crate::game) struct EffectAssets {
    pub ring: Handle<Mesh>,
    pub strip: Handle<Mesh>,
    pub warning_rings: [Handle<Mesh>; 2],
    pub growth: Handle<StandardMaterial>,
    pub warning: Handle<StandardMaterial>,
    pub warning_fill: Handle<StandardMaterial>,
    pub streak: Handle<Mesh>,
    pub flare: Handle<Mesh>,
    pub bolt: Handle<Mesh>,
    pub arrow: Handle<Mesh>,
    pub snap: Handle<Mesh>,
    pub sheet: Handle<Mesh>,
    pub shaft: Handle<StandardMaterial>,
    pub tracer: [Handle<StandardMaterial>; crate::game::mount_profile::WEAPONS.len()],
    pub amber: Handle<StandardMaterial>,
    pub core: Handle<StandardMaterial>,
    pub dust: Handle<StandardMaterial>,
    pub air: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(in crate::game) struct Bolt {
    pub start: Vec3,
    pub end: Vec3,
    pub born: f32,
    pub flight_s: f32,
    pub arc_m: f32,
    pub weapon: u8,
    pub first_contact: bool,
    pub target: (u64, u64),
    pub offset: Vec3,
    /// Shooter lifetime and action sequence of the confirmed shot this projectile belongs to.
    pub shot: ((u64, u64), u16),
}

#[derive(Component)]
pub(in crate::game) struct Telegraph {
    pub owner: Entity,
    pub fill: bool,
    pub born: f32,
}

#[derive(Component)]
pub(in crate::game) struct Fading {
    pub born: f32,
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut vapor: ResMut<Assets<super::plume::Vapor>>,
) {
    let shaft = materials.add(StandardMaterial {
        metallic: 0.16,
        perceptual_roughness: 0.68,
        cull_mode: None,
        ..default()
    });
    let mut surface = |base_color: Color, alpha_mode: AlphaMode| {
        materials.add(StandardMaterial {
            base_color,
            alpha_mode,
            unlit: true,
            cull_mode: None,
            ..default()
        })
    };
    let tracer = std::array::from_fn(|i| {
        let w = weapon_profile(i as u8);
        let tint = w.projectile_color.to_linear();
        surface(
            Color::linear_rgba(
                tint.red + w.projectile_emissive.red,
                tint.green + w.projectile_emissive.green,
                tint.blue + w.projectile_emissive.blue,
                0.88,
            ),
            AlphaMode::Add,
        )
    });
    commands.init_resource::<super::Strikes>();
    commands.init_resource::<super::PendingShots>();
    let assets = EffectAssets {
        ring: meshes.add(Annulus::new(0.42, 0.5)),
        warning_rings: [
            meshes.add(geometry::warning_ring(false)),
            meshes.add(geometry::warning_ring(true)),
        ],
        strip: meshes.add(
            Plane3d::default()
                .mesh()
                .size(1.0, 1.0)
                .build()
                .translated_by(Vec3::Z * 0.5),
        ),
        bolt: meshes.add(geometry::bolt(false)),
        arrow: meshes.add(geometry::bolt(true)),
        streak: meshes.add(geometry::streak()),
        flare: meshes.add(geometry::flare()),
        snap: meshes.add(geometry::snap()),
        sheet: meshes.add(Rectangle::new(1.0, 1.0)),
        shaft,
        tracer,
        growth: surface(Color::srgba(1.0, 0.78, 0.30, 0.80), AlphaMode::Blend),
        warning: surface(Color::srgba(0.69, 0.20, 0.09, 0.30), AlphaMode::Blend),
        warning_fill: surface(Color::srgba(1.0, 0.52, 0.18, 0.58), AlphaMode::Blend),
        amber: surface(Color::linear_rgba(3.2, 0.56, 0.065, 0.88), AlphaMode::Add),
        core: surface(Color::linear_rgba(5.8, 3.2, 0.85, 0.98), AlphaMode::Add),
        dust: surface(Color::srgba(0.70, 0.56, 0.39, 0.82), AlphaMode::Blend),
        air: surface(Color::srgba(0.76, 0.88, 0.89, 0.54), AlphaMode::Blend),
    };
    let pool = super::pool::EffectPool::build(&mut commands, &assets, &mut vapor);
    commands.insert_resource(pool);
    commands.insert_resource(assets);
}

pub(super) fn spawn_growth(commands: &mut Commands, assets: &EffectAssets, at: Vec3, now: f32) {
    commands.spawn((
        Mesh3d(assets.ring.clone()),
        MeshMaterial3d(assets.growth.clone()),
        bevy::light::NotShadowCaster,
        Transform::from_translation(at + Vec3::Y * 0.03)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        Fading { born: now },
    ));
}
