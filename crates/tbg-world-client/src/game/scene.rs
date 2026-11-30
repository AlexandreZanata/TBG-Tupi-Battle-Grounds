//! Shared region, mounted entities and camera presentation for C022.

use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::FRAC_PI_2,
};

use bevy::{core_pipeline::tonemapping::Tonemapping, prelude::*};
use tbg_world_core::{
    RegionId,
    content::{Bounds, DefinitionKind, RegionDefinition},
    preview_region_key,
};

use tbg_world_protocol::EntityLife;

use crate::assets::{AssetCatalog, AssetId, Registry, spawn_asset};

use super::{GameCatalog, GameFrame, RenderEntity};

const CM_TO_METERS: f32 = 0.01;
const CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 11.0, 13.0);
const OBSTACLE_HEIGHT: f32 = 2.4;

#[derive(Component)]
pub(super) struct WorldCamera;

#[derive(Component)]
pub(super) struct TargetMarker;

#[derive(Resource)]
pub(super) struct SceneAssets {
    ground: Handle<StandardMaterial>,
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
        ground: materials.add(StandardMaterial {
            base_color: Color::srgb(0.22, 0.28, 0.22),
            perceptual_roughness: 1.0,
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
    commands.insert_resource(ClearColor(Color::srgb(0.11, 0.13, 0.16)));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 300.0,
        ..default()
    });
    commands.spawn((
        WorldCamera,
        Camera3d::default(),
        // Match the Asset Lab's LUT-free tonemapper on all desktop targets.
        Tonemapping::Linear,
        follow_transform(Vec3::ZERO),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 2600.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.7, -0.9, 0.0)),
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

    let Some(registry) = asset_catalog.registry() else {
        return;
    };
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

fn clear_avatars(commands: &mut Commands, scene: &mut RegionScene) {
    for avatar in std::mem::take(&mut scene.avatars).into_values() {
        commands.entity(avatar.entity).despawn();
    }
}

fn asset_for(registry: &Registry, catalog: &GameCatalog, content_ref: u16) -> Option<AssetId> {
    let definition = catalog.0.definition_id(content_ref)?;
    let kind = match definition.kind {
        DefinitionKind::Creature => "creature",
        DefinitionKind::Mount => "mount",
        _ => return None,
    };
    // An unknown bound asset uses the registry's visible fallback.
    registry
        .presenting(kind, definition.key)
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
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x, size.y))),
        MeshMaterial3d(assets.ground.clone()),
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
