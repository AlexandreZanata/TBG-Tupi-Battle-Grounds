//! Dynamic avatar synchronization, model pooling, and remote aim resolution.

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
    riders::MountStyleTarget,
    sync::{ACTION_DUAL_ATTACK, ACTION_SHOOT},
};
use super::{
    Avatar, CM_TO_METERS, POOL_PER_ASSET, Pooled, RegionScene, SceneAssets, lifetime, position,
};
use crate::assets::{AssetCatalog, AssetId, CatalogState, Registry, spawn_asset};

pub(in crate::game) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    settings: Res<crate::game::settings::SettingsState>,
    look: Res<crate::game::camera_mode::Look>,
    game_catalog: Res<GameCatalog>,
    asset_catalog: Res<AssetCatalog>,
    assets: Res<SceneAssets>,
    orders: Res<Orders>,
    mut scene: ResMut<RegionScene>,
    mut targets: Query<(&mut AvatarTarget, Option<&mut MountStyleTarget>)>,
    mut visible: Local<Vec<(u64, u64)>>,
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
    visible.clear();
    visible.extend(frame.entities.iter().map(lifetime));
    visible.sort_unstable();
    let RegionScene { avatars, pool, .. } = &mut *scene;
    avatars.retain(|key, avatar| {
        let stays = visible.binary_search(key).is_ok();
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
        let is_shooting = matches!(entity.action, ACTION_SHOOT | ACTION_DUAL_ATTACK);
        let aim_key = if is_shooting || !entity.local {
            entity.rider.aim
        } else {
            frame.target
        };
        let aim_at = aim_key.and_then(|aimed| {
            let other = frame.entities.iter().find(|other| {
                lifetime(other) == aimed && (is_shooting || other.life == EntityLife::Live)
            })?;
            let scale = catalog::presentation_scale(&game_catalog.0, other.content_ref);
            Some(position(other) + Vec3::Y * (0.55 * scale))
        });
        let aim_at = if entity.local && look.first && look.captured && !is_shooting {
            Some(look.sight())
        } else {
            aim_at
        };
        let target = AvatarTarget {
            key,
            position: position(entity),
            travel: entity.travel,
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
            confirmed_shot: entity.confirmed_shot,
            appearance: entity.appearance,
            rider: entity.rider,
        };
        let asset_name = if on_foot {
            let look = crate::game::roster::visible(entity.appearance, entity.local, &settings);
            Some(look.id.as_str())
        } else {
            asset_for(registry, &game_catalog, entity.content_ref)
        };
        let Some(asset_name) = asset_name else {
            continue;
        };
        let style = saddled.then(|| MountStyleTarget {
            content_ref: entity.content_ref,
            style: frame.mount_styles.get(&key).copied().unwrap_or_default(),
        });
        if let Some(avatar) = scene.avatars.get(&key) {
            // An Evolution keeps the same model and grows it in place.
            if avatar.asset.as_str() == asset_name && avatar.local == entity.local {
                if let Ok((mut current, mount_style)) = targets.get_mut(avatar.entity) {
                    *current = target;
                    if let (Some(style), Some(mut previous)) = (style, mount_style)
                        && *previous != style
                    {
                        *previous = style;
                    }
                }
                continue;
            }
            commands.entity(avatar.entity).despawn();
            scene.avatars.remove(&key);
        }
        let Some(asset) = AssetId::parse(asset_name) else {
            continue;
        };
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
        if let Some(style) = style {
            commands.entity(root).insert(style);
        }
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

fn asset_for<'a>(
    registry: Option<&'a Registry>,
    catalog: &GameCatalog,
    content_ref: u16,
) -> Option<&'a str> {
    let definition = catalog.0.definition_id(content_ref)?;
    if let Some(role) = super::farmers::Role::from_definition(definition.key) {
        return Some(role.asset());
    }
    let kind = match definition.kind {
        DefinitionKind::Creature => "creature",
        DefinitionKind::Mount => "mount",
        DefinitionKind::Rider => "rider",
        _ => return None,
    };
    // Keep each visible authoritative lifetime even if its art is unavailable.
    registry
        .and_then(|registry| registry.presenting(kind, definition.key))
        .map(AssetId::as_str)
        .or(Some("missing_preview_binding"))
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
