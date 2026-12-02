//! Dynamic avatar synchronization, model pooling, and remote aim resolution.

use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::super::{
    GameCatalog, GameFrame,
    avatar::{AvatarState, AvatarTarget},
    catalog,
    locomotion::Locomotion,
    orders::{Order, Orders},
    sync,
};
use super::{
    Avatar, CM_TO_METERS, POOL_PER_ASSET, Pooled, RegionScene, SceneAssets, lifetime, position,
};
use crate::assets::{AssetCatalog, AssetId, CatalogState, Registry, spawn_asset};

pub(in crate::game) fn update(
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
            if !avatar.poolable || avatar.local || parked.len() >= POOL_PER_ASSET {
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
        let scale = catalog::presentation_scale(&game_catalog.0, target.content_ref);
        Some(position(target) + Vec3::Y * (0.55 * scale))
    });
    for entity in &frame.entities {
        let key = lifetime(entity);
        let kind = game_catalog
            .0
            .definition_id(entity.content_ref)
            .map(|id| id.kind);
        let poolable = kind == Some(DefinitionKind::Creature);
        let saddled = kind == Some(DefinitionKind::Mount);
        let on_foot = kind == Some(DefinitionKind::Rider);
        let ridden = saddled && entity.life != EntityLife::Parked;
        let aim_at = if entity.local {
            selected_aim
        } else if (ridden || on_foot)
            && matches!(
                entity.action,
                sync::ACTION_SHOOT | sync::ACTION_RELOAD | sync::ACTION_DUAL_ATTACK
            )
        {
            let weapon_range_m = game_catalog
                .0
                .mount()
                .weapon_by_id(entity.weapon_id)
                .unwrap_or_else(|| game_catalog.0.mount().weapon())
                .range_cm() as f32
                * 0.01
                + 2.0;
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
                    let scale = catalog::presentation_scale(&game_catalog.0, other.content_ref);
                    position(other) + Vec3::Y * (0.55 * scale)
                })
        } else {
            None
        };
        let target = AvatarTarget {
            key,
            position: position(entity),
            server_yaw: entity.facing_radians,
            scale: catalog::presentation_scale(&game_catalog.0, entity.content_ref),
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
        let reused = (poolable && !entity.local)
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
                poolable,
            },
        );
    }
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
