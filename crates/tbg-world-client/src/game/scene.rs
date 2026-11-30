//! Shared region, mounted entities and camera presentation for C022.

use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::FRAC_PI_2,
};

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};
use tbg_world_core::{
    RegionId,
    content::{Bounds, DefinitionKind, RegionDefinition},
    preview_region_key,
};

use tbg_world_protocol::EntityLife;

use crate::assets::{AnimationRequest, AssetCatalog, AssetId, CatalogState, Registry, spawn_asset};

use super::{GameCatalog, GameFrame, RenderEntity};

const CM_TO_METERS: f32 = 0.01;
/// About 40 degrees down at 13 m, like the prototype's Trail preset.
const CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 8.4, 10.0);
/// The `theropod_light_v1` walk clip's authored ground speed.
const WALK_REFERENCE: f32 = 1.4;
const WALKING: f32 = 0.25;
const HAZE: Color = Color::srgb(0.63, 0.72, 0.70);
const OBSTACLE_HEIGHT: f32 = 2.4;
const TARGET_PICK_RADIUS_PX: f32 = 42.0;

#[derive(Component)]
pub(super) struct WorldCamera;

#[derive(Component)]
pub(super) struct TargetMarker;

/// Presentation speed of one avatar, from its rendered (interpolated) motion.
#[derive(Component)]
pub(super) struct AvatarMotion {
    previous: Vec3,
    speed: f32,
    defeated: bool,
}

#[derive(Resource)]
pub(super) struct SceneAssets {
    capital_ground: Handle<StandardMaterial>,
    forest_ground: Handle<StandardMaterial>,
    passage: Handle<StandardMaterial>,
    obstacle: Handle<StandardMaterial>,
    local_marker_mesh: Handle<Mesh>,
    local_marker_material: Handle<StandardMaterial>,
}

#[derive(Clone, Copy)]
struct Avatar {
    entity: Entity,
    content_ref: u16,
    local: bool,
}

#[derive(Resource, Default)]
pub(super) struct RegionScene {
    region: Option<RegionId>,
    epoch: u64,
    terrain: Option<Entity>,
    avatars: BTreeMap<(u64, u64), Avatar>,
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
    commands.insert_resource(SceneAssets {
        capital_ground: materials.add(StandardMaterial {
            base_color: Color::srgb(0.52, 0.45, 0.33),
            perceptual_roughness: 1.0,
            ..default()
        }),
        forest_ground: materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.42, 0.22),
            perceptual_roughness: 1.0,
            ..default()
        }),
        passage: materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.81, 0.90),
            unlit: true,
            ..default()
        }),
        obstacle: materials.add(StandardMaterial {
            base_color: Color::srgb(0.39, 0.37, 0.32),
            perceptual_roughness: 1.0,
            ..default()
        }),
        local_marker_mesh: meshes.add(Annulus::new(0.82, 0.90)),
        local_marker_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.73, 0.97, 0.87),
            unlit: true,
            ..default()
        }),
    });
    // The Ancestral Forest look of the offline prototype (SR04/SR05).
    commands.insert_resource(ClearColor(HAZE));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.76, 0.85, 0.95),
        brightness: 1_600.0,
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
                start: 38.0,
                end: 125.0,
            },
            ..default()
        },
        // Match the Asset Lab's LUT-free tonemapper on all desktop targets.
        Tonemapping::Linear,
        follow_transform(Vec3::ZERO),
    ));
    commands.insert_resource(DirectionalLightShadowMap { size: 2048 });
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.92, 0.76),
            illuminance: 5_200.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.1,
            maximum_distance: 46.0,
            first_cascade_far_bound: 46.0,
            overlap_proportion: 0.2,
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.65, -1.18, 0.0)),
    ));
}

pub(super) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    game_catalog: Res<GameCatalog>,
    asset_catalog: Res<AssetCatalog>,
    assets: Res<SceneAssets>,
    mut scene: ResMut<RegionScene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut poses: Query<&mut Transform, Without<WorldCamera>>,
    camera: Single<&mut Transform, With<WorldCamera>>,
) {
    if scene.region != frame.region_id {
        if let Some(terrain) = scene.terrain.take() {
            commands.entity(terrain).despawn();
        }
        scene.region = frame.region_id;
        scene.terrain = frame
            .region_id
            .and_then(preview_region_key)
            .and_then(|key| game_catalog.0.region(key))
            .map(|region| spawn_terrain(&mut commands, &mut meshes, &assets, region));
        clear_avatars(&mut commands, &mut scene);
    }
    if scene.epoch != frame.epoch {
        scene.epoch = frame.epoch;
        clear_avatars(&mut commands, &mut scene);
    }
    let local = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .map_or(Vec3::ZERO, position);
    *camera.into_inner() = follow_transform(local);

    if matches!(asset_catalog.state(), CatalogState::Loading) {
        return;
    }
    let registry = asset_catalog.registry();
    let visible: BTreeSet<_> = frame.entities.iter().map(lifetime).collect();
    scene.avatars.retain(|key, avatar| {
        let stays = visible.contains(key);
        if !stays {
            commands.entity(avatar.entity).despawn();
        }
        stays
    });
    for entity in &frame.entities {
        let key = lifetime(entity);
        let mut orientation = Quat::from_rotation_y(entity.facing_radians);
        if entity.life == EntityLife::Defeated {
            orientation *= Quat::from_rotation_z(FRAC_PI_2);
        }
        let pose = Transform::from_translation(position(entity)).with_rotation(orientation);
        if let Some(avatar) = scene.avatars.get(&key).copied() {
            if avatar.content_ref == entity.content_ref && avatar.local == entity.local {
                if let Ok(mut current) = poses.get_mut(avatar.entity) {
                    *current = pose;
                }
                continue;
            }
            commands.entity(avatar.entity).despawn();
            scene.avatars.remove(&key);
        }
        let Some(asset) = asset_for(registry, &game_catalog, entity.content_ref) else {
            continue;
        };
        let root = spawn_asset(&mut commands, asset, pose);
        commands.entity(root).insert((
            AvatarMotion {
                previous: pose.translation,
                speed: 0.0,
                defeated: entity.life == EntityLife::Defeated,
            },
            AnimationRequest::looping("idle"),
        ));
        if entity.local {
            commands.spawn((
                Mesh3d(assets.local_marker_mesh.clone()),
                MeshMaterial3d(assets.local_marker_material.clone()),
                Transform::from_xyz(0.0, 0.02, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                ChildOf(root),
            ));
        }
        scene.avatars.insert(
            key,
            Avatar {
                entity: root,
                content_ref: entity.content_ref,
                local: entity.local,
            },
        );
    }
}

/// Idle or Walk from the rendered motion, with the walk cadence following
/// the speed. Presentation only: the server owns movement (C009, C022-I03).
pub(super) fn animate(
    time: Res<Time>,
    mut avatars: Query<(&Transform, &mut AvatarMotion, &mut AnimationRequest)>,
) {
    let delta = time.delta_secs();
    if delta <= 0.0 {
        return;
    }
    let blend = 1.0 - (-10.0 * delta).exp();
    for (transform, mut motion, mut request) in &mut avatars {
        let step = transform.translation.distance(motion.previous) / delta;
        motion.previous = transform.translation;
        motion.speed += (step.min(8.0) - motion.speed) * blend;
        let walking = motion.speed > WALKING && !motion.defeated;
        let state = if walking { "walk" } else { "idle" };
        if request.state != state {
            request.state = state.to_owned();
        }
        request.speed = if walking {
            (motion.speed / WALK_REFERENCE).clamp(0.5, 1.8)
        } else {
            1.0
        };
        request.paused = motion.defeated;
    }
}

pub(super) fn highlight(
    frame: Res<GameFrame>,
    marker: Single<(&mut Transform, &mut Visibility), With<TargetMarker>>,
) {
    let (mut transform, mut visibility) = marker.into_inner();
    match frame
        .entities
        .iter()
        .find(|entity| frame.target == Some(lifetime(entity)))
    {
        Some(target) => {
            transform.translation = position(target) + Vec3::Y * 0.02;
            *visibility = Visibility::Visible;
        }
        None => *visibility = Visibility::Hidden,
    }
}

pub(super) fn pointer_target(
    frame: &GameFrame,
    catalog: &GameCatalog,
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
) -> Option<(u64, u64)> {
    frame
        .entities
        .iter()
        .filter(|entity| {
            entity.life == EntityLife::Live
                && catalog
                    .0
                    .definition_id(entity.content_ref)
                    .is_some_and(|definition| definition.kind == DefinitionKind::Creature)
        })
        .filter_map(|entity| {
            let center = position(entity) + Vec3::Y * 0.65;
            let screen = camera.world_to_viewport(transform, center).ok()?;
            let distance = screen.distance_squared(cursor);
            (distance <= TARGET_PICK_RADIUS_PX.powi(2)).then_some((lifetime(entity), distance))
        })
        .min_by(|(_, left), (_, right)| left.total_cmp(right))
        .map(|(target, _)| target)
}

fn clear_avatars(commands: &mut Commands, scene: &mut RegionScene) {
    for avatar in std::mem::take(&mut scene.avatars).into_values() {
        commands.entity(avatar.entity).despawn();
    }
}

fn asset_for(
    registry: Option<&Registry>,
    catalog: &GameCatalog,
    content_ref: u16,
) -> Option<AssetId> {
    let definition = catalog.0.definition_id(content_ref)?;
    let kind = match definition.kind {
        DefinitionKind::Creature => "creature",
        DefinitionKind::Mount => "mount",
        _ => return None,
    };
    // Keep each visible authoritative lifetime even if its art is unavailable.
    registry
        .and_then(|registry| registry.presenting(kind, definition.key))
        .cloned()
        .or_else(|| AssetId::parse("missing_preview_binding"))
}

fn spawn_terrain(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &SceneAssets,
    definition: &RegionDefinition,
) -> Entity {
    let root = commands
        .spawn((Transform::default(), Visibility::default()))
        .id();
    let (size, center) = rectangle(definition.bounds());
    let ground = if definition.key() == "outer-forest" {
        &assets.forest_ground
    } else {
        &assets.capital_ground
    };
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x, size.y))),
        MeshMaterial3d(ground.clone()),
        Transform::from_translation(center),
        ChildOf(root),
    ));
    for &bounds in definition.obstacles() {
        let (size, center) = rectangle(bounds);
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(size.x, OBSTACLE_HEIGHT, size.y))),
            MeshMaterial3d(assets.obstacle.clone()),
            Transform::from_translation(center + Vec3::Y * (OBSTACLE_HEIGHT / 2.0)),
            ChildOf(root),
        ));
    }
    for passage in definition.passages() {
        let (size, center) = rectangle(passage.trigger());
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x, size.y))),
            MeshMaterial3d(assets.passage.clone()),
            Transform::from_translation(center + Vec3::Y * 0.01),
            ChildOf(root),
        ));
    }
    root
}

fn rectangle(bounds: Bounds) -> (Vec2, Vec3) {
    let min = bounds.min();
    let max = bounds.max();
    let a = Vec2::new(min.x_cm as f32, min.z_cm as f32) * CM_TO_METERS;
    let b = Vec2::new(max.x_cm as f32, max.z_cm as f32) * CM_TO_METERS;
    let center = (a + b) * 0.5;
    (b - a, Vec3::new(center.x, 0.0, center.y))
}

fn lifetime(entity: &RenderEntity) -> (u64, u64) {
    (entity.id, entity.generation)
}

fn position(entity: &RenderEntity) -> Vec3 {
    Vec3::new(entity.x_cm * CM_TO_METERS, 0.0, entity.z_cm * CM_TO_METERS)
}

fn follow_transform(local: Vec3) -> Transform {
    let focus = local + Vec3::Y * 0.65;
    Transform::from_translation(focus + CAMERA_OFFSET).looking_at(focus, Vec3::Y)
}
