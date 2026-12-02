//! Effect meshes, materials, and transient fading particle spawner (`ADR-0028`, `ADR-0030`).

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::game::mount_profile::{WeaponVisualProfile, weapon_profile};

#[derive(Clone, Copy)]
pub(in crate::game) enum Kind {
    Order,
    Impact,
    Growth,
    MuzzleFlash,
    GunSmoke,
}

impl Kind {
    pub(super) const fn seconds(self) -> f32 {
        match self {
            Self::Order => 0.5,
            Self::Impact => 0.30,
            Self::Growth => 1.1,
            Self::MuzzleFlash => 0.09,
            Self::GunSmoke => 0.48,
        }
    }

    pub(super) fn scale(self, t: f32) -> f32 {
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
pub(in crate::game) struct EffectAssets {
    pub ring: Handle<Mesh>,
    pub burst: Handle<Mesh>,
    pub strip: Handle<Mesh>,
    pub order: Handle<StandardMaterial>,
    pub impact: Handle<StandardMaterial>,
    pub growth: Handle<StandardMaterial>,
    pub warning: Handle<StandardMaterial>,
    pub warning_fill: Handle<StandardMaterial>,
    pub muzzle_flash: Handle<StandardMaterial>,
    pub gun_smoke: Handle<StandardMaterial>,
    pub bolt: Handle<Mesh>,
    pub pellet: Handle<Mesh>,
    pub slug: Handle<Mesh>,
    pub bolt_material: Handle<StandardMaterial>,
    pub pellet_material: Handle<StandardMaterial>,
    pub slug_material: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(in crate::game) struct Bolt {
    pub start: Vec3,
    pub end: Vec3,
    pub born: f32,
    pub flight_s: f32,
    pub arc_m: f32,
}

#[derive(Component)]
pub(in crate::game) struct Telegraph {
    pub owner: Entity,
    pub fill: bool,
    pub born: f32,
}

pub(super) const WINDUP_SECONDS: f32 = 0.8;

#[derive(Component)]
pub(in crate::game) struct Fading {
    pub born: f32,
    pub kind: Kind,
    pub drift: Vec3,
}

pub(in crate::game) fn setup(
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

    commands.init_resource::<super::Strikes>();
    commands.init_resource::<super::PendingShots>();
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

pub(super) fn spawn(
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
