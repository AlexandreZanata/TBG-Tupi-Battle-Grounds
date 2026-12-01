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
use tbg_world_core::{RegionId, content::DefinitionKind};

use tbg_world_protocol::EntityLife;

use crate::assets::{AssetCatalog, AssetId, CatalogState, Registry, spawn_asset};

use super::{
    GameCatalog, GameFrame, RenderEntity,
    avatar::{AvatarState, AvatarTarget},
    locomotion::Locomotion,
    orders::{Order, Orders},
};

const CM_TO_METERS: f32 = 0.01;
const HAZE: Color = Color::srgb(0.56, 0.69, 0.68);
const TARGET_PICK_RADIUS_PX: f32 = 42.0;

#[derive(Component)]
pub(super) struct WorldCamera;

#[derive(Component)]
pub(super) struct TargetMarker;

#[derive(Resource)]
pub(super) struct SceneAssets {
    local_marker_mesh: Handle<Mesh>,
    local_marker_material: Handle<StandardMaterial>,
}

#[derive(Clone)]
struct Avatar {
    entity: Entity,
    asset: AssetId,
    local: bool,
}

/// A model kept hidden for reuse: respawning creatures skip scene
/// instancing, which otherwise stalls a frame during farming (PERF).
#[derive(Component)]
pub(super) struct Pooled;

/// Hidden models kept per asset.
const POOL_PER_ASSET: usize = 6;

#[derive(Resource, Default)]
pub(super) struct RegionScene {
    region: Option<RegionId>,
    epoch: u64,
    pool: BTreeMap<AssetId, Vec<Entity>>,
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

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    game_catalog: Res<GameCatalog>,
    asset_catalog: Res<AssetCatalog>,
    assets: Res<SceneAssets>,
    orders: Res<Orders>,
    mut scene: ResMut<RegionScene>,
    mut targets: Query<&mut AvatarTarget>,
) {
    if scene.region != frame.region_id {
        scene.region = frame.region_id;
        clear_avatars(&mut commands, &mut scene);
    }
    if scene.epoch != frame.epoch {
        scene.epoch = frame.epoch;
        clear_avatars(&mut commands, &mut scene);
    }
    if matches!(asset_catalog.state(), CatalogState::Loading) {
        return;
    }
    let registry = asset_catalog.registry();
    let visible: BTreeSet<_> = frame.entities.iter().map(lifetime).collect();
    let RegionScene { avatars, pool, .. } = &mut *scene;
    avatars.retain(|key, avatar| {
        let stays = visible.contains(key);
        if !stays {
            let parked = pool.entry(avatar.asset.clone()).or_default();
            if avatar.local || parked.len() >= POOL_PER_ASSET {
                commands.entity(avatar.entity).despawn();
            } else {
                commands
                    .entity(avatar.entity)
                    .insert((Pooled, Visibility::Hidden));
                parked.push(avatar.entity);
            }
        }
        stays
    });
    let engaged = match orders.order {
        Order::Engage(key) => frame
            .entities
            .iter()
            .find(|entity| lifetime(entity) == key)
            .map(position),
        _ => None,
    };
    let selected_aim = frame.target.and_then(|key| {
        let target = frame
            .entities
            .iter()
            .find(|entity| lifetime(entity) == key && entity.life == EntityLife::Live)?;
        let scale = super::catalog::presentation_scale(&game_catalog.0, target.content_ref);
        Some(position(target) + Vec3::Y * (0.55 * scale))
    });
    let weapon_range_m = game_catalog.0.mount().weapon().range_cm() as f32 * 0.01 + 2.0;
    for entity in &frame.entities {
        let key = lifetime(entity);
        let kind = game_catalog
            .0
            .definition_id(entity.content_ref)
            .map(|id| id.kind);
        let saddled = kind == Some(DefinitionKind::Mount);
        let on_foot = kind == Some(DefinitionKind::Rider);
        let ridden = saddled && entity.life != EntityLife::Parked;
        let aim_at = if entity.local {
            selected_aim
        } else if (ridden || on_foot)
            && matches!(
                entity.action,
                super::sync::ACTION_SHOOT | super::sync::ACTION_RELOAD
            )
        {
            let from = position(entity);
            frame
                .entities
                .iter()
                .filter(|other| {
                    other.life == EntityLife::Live
                        && game_catalog
                            .0
                            .definition_id(other.content_ref)
                            .is_some_and(|id| id.kind == DefinitionKind::Creature)
                })
                .filter(|other| position(other).distance(from) <= weapon_range_m)
                .min_by(|a, b| {
                    position(a)
                        .distance(from)
                        .total_cmp(&position(b).distance(from))
                })
                .map(|other| {
                    let scale =
                        super::catalog::presentation_scale(&game_catalog.0, other.content_ref);
                    position(other) + Vec3::Y * (0.55 * scale)
                })
        } else {
            None
        };
        let target = AvatarTarget {
            key,
            position: position(entity),
            server_yaw: entity.facing_radians,
            scale: super::catalog::presentation_scale(&game_catalog.0, entity.content_ref),
            life: entity.life,
            hp: entity.hp,
            local: entity.local,
            face: engaged.filter(|_| entity.local),
            action: entity.action,
            charge: charge_shape(&game_catalog, entity.content_ref),
            ridden,
            saddled,
            on_foot,
            aim_at,
            weapon_id: entity.weapon_id,
            action_seq: entity.action_seq,
        };
        let Some(asset) = asset_for(registry, &game_catalog, entity.content_ref) else {
            continue;
        };
        if let Some(avatar) = scene.avatars.get(&key).cloned() {
            // An Evolution keeps the same model and grows it in place.
            if avatar.asset == asset && avatar.local == entity.local {
                if let Ok(mut current) = targets.get_mut(avatar.entity) {
                    *current = target;
                }
                continue;
            }
            commands.entity(avatar.entity).despawn();
            scene.avatars.remove(&key);
        }
        let pose = Transform::from_translation(target.position)
            .with_rotation(Quat::from_rotation_y(target.server_yaw));
        let reused = (!entity.local)
            .then(|| scene.pool.get_mut(&asset).and_then(Vec::pop))
            .flatten();
        let root = match reused {
            Some(root) => {
                commands
                    .entity(root)
                    .remove::<Pooled>()
                    .insert((pose, Visibility::Inherited));
                root
            }
            None => spawn_asset(&mut commands, asset.clone(), pose),
        };
        commands
            .entity(root)
            .insert((target, AvatarState::new(&target), Locomotion::default()));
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
                asset,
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

/// The live entity under the cursor, other than the local character, and
/// whether it is a creature (target) or a player (follow).
pub(super) fn pointer_target(
    frame: &GameFrame,
    catalog: &GameCatalog,
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
) -> Option<((u64, u64), bool)> {
    frame
        .entities
        .iter()
        .filter(|entity| entity.life == EntityLife::Live && !entity.local)
        .filter_map(|entity| {
            let definition = catalog.0.definition_id(entity.content_ref)?;
            let creature = definition.kind == DefinitionKind::Creature;
            let scale = super::catalog::presentation_scale(&catalog.0, entity.content_ref);
            let center = position(entity) + Vec3::Y * 0.65 * scale;
            let screen = camera.world_to_viewport(transform, center).ok()?;
            let distance = screen.distance_squared(cursor);
            let radius = TARGET_PICK_RADIUS_PX * scale;
            (distance <= radius.powi(2)).then_some(((lifetime(entity), creature), distance))
        })
        .min_by(|(_, left), (_, right)| left.total_cmp(right))
        .map(|(target, _)| target)
}

fn clear_avatars(commands: &mut Commands, scene: &mut RegionScene) {
    for avatar in std::mem::take(&mut scene.avatars).into_values() {
        commands.entity(avatar.entity).despawn();
    }
    for entity in std::mem::take(&mut scene.pool).into_values().flatten() {
        commands.entity(entity).despawn();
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
        DefinitionKind::Rider => "rider",
        _ => return None,
    };
    // Keep each visible authoritative lifetime even if its art is unavailable.
    registry
        .and_then(|registry| registry.presenting(kind, definition.key))
        .cloned()
        .or_else(|| AssetId::parse("missing_preview_binding"))
}

/// A charging species' run length and body width, in meters.
fn charge_shape(catalog: &GameCatalog, content_ref: u16) -> Option<(f32, f32)> {
    let id = catalog.0.definition_id(content_ref)?;
    let (_, species) = catalog.0.species(id.key)?;
    let charge = species.charge()?;
    let length = (charge.step_cm * i32::from(charge.charge_ticks)) as f32 * CM_TO_METERS;
    Some((
        length,
        2.0 * species.footprint_half_extent_cm() as f32 * CM_TO_METERS,
    ))
}

fn lifetime(entity: &RenderEntity) -> (u64, u64) {
    (entity.id, entity.generation)
}

fn position(entity: &RenderEntity) -> Vec3 {
    Vec3::new(entity.draw_x_cm, 0.0, entity.draw_z_cm) * CM_TO_METERS
}
