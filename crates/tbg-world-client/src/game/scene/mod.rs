//! Shared region, mounted entities and camera presentation for C022.

mod antialias;
mod atmosphere;
mod avatars;
pub(super) mod farmers;
mod look;
mod markers;
mod pick;
mod render_budget;
mod render_scale;
mod sky;
mod sky_fill;
mod surface;
#[cfg(target_arch = "wasm32")]
pub(super) mod web_sharpening;
pub(super) use surface::finish as finish_surfaces;

pub(super) use atmosphere::AtmospherePlugin;
pub(in crate::game) use atmosphere::CelestialLight;
pub(in crate::game) use atmosphere::known as atmosphere_known;
pub(super) use avatars::update;
pub(super) use markers::highlight;
pub(super) use pick::{
    FittedMeshes, Picker, build as build_pick_rigs, invalidate as invalidate_pick_rigs,
};
pub(super) use render_budget::{apply as apply_render_budget, light_shadows};
pub(super) use render_scale::apply as apply_render_scale;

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
const HAZE: Color = Color::srgb(0.60, 0.72, 0.72);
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
    /// An explorer on foot or a ridden mount: what a gateway's effect may dissolve (ADR-0061).
    pub(super) traveller: bool,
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
    mut images: ResMut<Assets<Image>>,
    settings: Res<super::settings::SettingsState>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut skies: ResMut<Assets<sky::Sky>>,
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
    // desktop targets: warm late-morning tropical sun paired with balanced
    // sky-and-canopy indirect fill (sky_fill IBL + ambient). These are the starting
    // values; `atmosphere` replaces them with the region's profile (ENV06).
    commands.insert_resource(ClearColor(HAZE));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.80, 0.88, 0.94),
        brightness: 1_240.0,
        ..default()
    });
    let mut camera = commands.spawn((
        WorldCamera,
        Camera3d::default(),
        sky_fill::environment(&mut images),
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            far: 155.0,
            ..default()
        }),
        DistanceFog {
            color: HAZE,
            directional_light_color: Color::srgba(1.0, 0.84, 0.64, 0.44),
            directional_light_exponent: 7.5,
            falloff: FogFalloff::Linear {
                start: 30.0,
                end: 132.0,
            },
            ..default()
        },
        // Analytical LUT-free ACES tonemapping: identical across Linux, Windows and WebGL2.
        Tonemapping::AcesFitted,
        super::avatar::follow_transform(Vec3::ZERO),
    ));
    // Antialiasing and contact shade follow the profile (`render_budget::apply`).
    look::configure(&mut camera);
    let camera = camera.id();
    let dome = sky::spawn(&mut commands, camera, &mut meshes, &mut images, &mut skies);
    commands.insert_resource(atmosphere::SkyMaterial(dome));
    // Bevy aligns directional cascades to shadow-map texels in light space.
    commands.insert_resource(DirectionalLightShadowMap {
        size: settings.detail.budget().sun_shadow_map,
    });
    commands.spawn((
        atmosphere::Sun,
        DirectionalLight {
            color: Color::srgb(1.0, 0.93, 0.80),
            illuminance: 10_600.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.013,
            shadow_normal_bias: 1.08,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 36.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.74, -0.80, 0.0)),
    ));
}

pub(super) fn lifetime(entity: &RenderEntity) -> (u64, u64) {
    (entity.id, entity.generation)
}

pub(super) fn position(entity: &RenderEntity) -> Vec3 {
    Vec3::new(entity.draw_x_cm, 0.0, entity.draw_z_cm) * CM_TO_METERS
}
