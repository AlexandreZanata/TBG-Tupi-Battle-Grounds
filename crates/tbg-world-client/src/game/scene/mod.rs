//! Shared region, mounted entities and camera presentation for C022.

mod avatars;
mod markers;

pub(super) use avatars::update;
pub(super) use markers::{highlight, pointer_target};

use std::{collections::BTreeMap, f32::consts::FRAC_PI_2};

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};
use tbg_world_core::RegionId;

use super::RenderEntity;
use crate::assets::AssetId;

pub(super) const CM_TO_METERS: f32 = 0.01;
const HAZE: Color = Color::srgb(0.56, 0.69, 0.68);
pub(super) const POOL_PER_ASSET: usize = 6;

#[derive(Component)]
pub(super) struct WorldCamera;

#[derive(Component)]
pub(super) struct TargetMarker;

#[derive(Component)]
pub(super) struct FollowMarker;

#[derive(Resource)]
pub(super) struct SceneAssets {
    pub(super) local_marker_mesh: Handle<Mesh>,
    pub(super) local_marker_material: Handle<StandardMaterial>,
}

#[derive(Clone)]
pub(super) struct Avatar {
    pub(super) entity: Entity,
    pub(super) asset: AssetId,
    pub(super) local: bool,
    pub(super) poolable: bool,
}

/// A model kept hidden for reuse: respawning creatures skip scene
/// instancing, which otherwise stalls a frame during farming (PERF).
#[derive(Component)]
pub(super) struct Pooled;

#[derive(Resource, Default)]
pub(super) struct RegionScene {
    pub(super) region: Option<RegionId>,
    pub(super) epoch: u64,
    pub(super) pool: BTreeMap<AssetId, Vec<Entity>>,
    pub(super) avatars: BTreeMap<(u64, u64), Avatar>,
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.init_resource::<RegionScene>();
    commands.spawn((
        TargetMarker,
        Mesh3d(meshes.add(Annulus::new(0.66, 0.74))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.99, 0.68, 0.28),
            unlit: true,
            ..default()
        })),
        Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        Visibility::Hidden,
    ));
    commands.spawn((
        FollowMarker,
        Mesh3d(meshes.add(Annulus::new(0.72, 0.82))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.26, 0.78, 1.0),
            unlit: true,
            ..default()
        })),
        Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        Visibility::Hidden,
    ));
    commands.insert_resource(SceneAssets {
        local_marker_mesh: meshes.add(Annulus::new(0.84, 0.91)),
        local_marker_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.97, 0.95),
            unlit: true,
            ..default()
        }),
    });
    // Sunlit Ancestral Forest lighting calibrated for LUT-free ACES on all
    // desktop targets (Linux, Windows, WebGL2): warm golden sun key light
    // paired with cool sky-bounce fill and a tight single shadow cascade
    // (WebGL2 parity choice; 2048 px across 42 m keeps shadows crisp).
    commands.insert_resource(ClearColor(HAZE));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.64, 0.78, 0.95),
        brightness: 620.0,
        ..default()
    });
    commands.spawn((
        WorldCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            far: 150.0,
            ..default()
        }),
        DistanceFog {
            color: HAZE,
            falloff: FogFalloff::Linear {
                start: 46.0,
                end: 132.0,
            },
            ..default()
        },
        // Analytical LUT-free ACES tonemapping: identical across Linux, Windows and WebGL2.
        Tonemapping::AcesFitted,
        super::avatar::follow_transform(Vec3::ZERO),
    ));
    commands.insert_resource(DirectionalLightShadowMap { size: 2048 });
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.92, 0.76),
            illuminance: 10_200.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 42.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.78, -0.92, 0.0)),
    ));
}

pub(super) fn lifetime(entity: &RenderEntity) -> (u64, u64) {
    (entity.id, entity.generation)
}

pub(super) fn position(entity: &RenderEntity) -> Vec3 {
    Vec3::new(entity.draw_x_cm, 0.0, entity.draw_z_cm) * CM_TO_METERS
}
