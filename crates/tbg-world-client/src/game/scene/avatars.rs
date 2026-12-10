//! Dynamic avatar synchronization, model pooling, and remote aim resolution.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::{EntityLife, UNARMED_SLOT};

use super::super::{
    GameCatalog, GameFrame,
    avatar::{AvatarState, AvatarTarget},
    catalog,
    locomotion::Locomotion,
    orders::{Order, Orders},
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
    stable: Res<crate::game::stable::StableUiState>,
    session: Option<Res<crate::game::Session>>,
    crossings: crate::game::transit::Crossings,
    ground: Res<crate::game::world_dressing::Dressing>,
    mut scene: ResMut<RegionScene>,
    (mut targets, mut motion): (Query<&mut AvatarTarget>, Query<&mut AvatarState>),
    mut mount_styles: Query<&mut crate::game::riders::MountStyleTarget>,
    mut visible: Local<Vec<(u64, u64)>>,
) {
    // ADR-0061: the traveller is still dissolving in the region being left.
    if crossings.holds_scene() {
        return;
    }
    if scene.region != frame.region_id || scene.epoch != frame.epoch {
        let carry = super::super::road_crossing::presentation_offset(
            &game_catalog.0,
            frame.arrival,
            scene.region,
            frame.region_id,
        )
        .and_then(|shift| {
            let new_key = frame
                .entities
                .iter()
                .find(|entity| entity.local)
                .map(lifetime)?;
            let (old_key, local) = scene.avatars.iter().find(|(_, avatar)| avatar.local)?;
            let old_key = *old_key;
            motion.get_mut(local.entity).ok()?.shown += shift;
            Some((new_key, scene.avatars.remove(&old_key)?))
        });
        clear_avatars(&mut commands, &mut scene);
        if let Some((key, local)) = carry {
            scene.avatars.insert(key, local);
        }
        scene.region = frame.region_id;
        scene.epoch = frame.epoch;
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
            // A bystander who steps into a gateway's trigger dissolves where they stood (ADR-0061).
            if avatar.traveller
                && !avatar.local
                && targets
                    .get(avatar.entity)
                    .is_ok_and(|last| crossings.left_by_gateway(last.position.xz()))
            {
                crate::game::transit::depart(&mut commands, avatar.entity, frame.region_id);
                return false;
            }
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
        let def_id = game_catalog.0.definition_id(entity.content_ref);
        let kind = def_id.map(|id| id.kind);
        // ADR-0066: mounted Bandit NPCs are Creature lifetimes with BanditProfile metadata;
        // render them as saddled dinosaurs carrying an armed faction rider through `riders::equip`.
        let bandit = def_id
            .filter(|id| id.kind == DefinitionKind::Creature)
            .and_then(|id| game_catalog.0.species(id.key))
            .and_then(|(_, species)| species.bandit());
        let poolable = kind == Some(DefinitionKind::Creature) && bandit.is_none();
        let saddled = kind == Some(DefinitionKind::Mount) || bandit.is_some();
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
            Some(
                ground.lift(position(other))
                    + Vec3::Y
                        * super::super::titans::Titan::aim_height(
                            &game_catalog.0,
                            other.content_ref,
                        )
                        * scale,
            )
        });
        // The claw slot: the explorer holds no weapon and fights through the dinosaur, so the
        // rider keeps holding the saddle instead of raising a firing pose at the target.
        let unarmed = entity.local
            && frame
                .arsenal
                .as_deref()
                .is_some_and(|belt| belt.armed == UNARMED_SLOT);
        let aim_at = if unarmed {
            None
        } else if entity.local && look.first && look.captured && !is_shooting {
            Some(look.sight())
        } else {
            aim_at
        };
        let target = AvatarTarget {
            key,
            position: ground.lift(position(entity)),
            travel: entity.travel,
            server_yaw: entity.facing_radians,
            scale: catalog::presentation_scale(&game_catalog.0, entity.content_ref),
            life: entity.life,
            hp: entity.hp,
            local: entity.local,
            face: engaged.filter(|_| entity.local),
            action: entity.action,
            aim_height: super::super::titans::Titan::aim_height(
                &game_catalog.0,
                entity.content_ref,
            ),
            warning: warning_shape(&game_catalog, entity.content_ref, entity.action),
            ridden,
            saddled,
            armor: if let Some(b) = bandit {
                u8::from(b.armored)
            } else if saddled {
                entity.pvp_flags >> tbg_world_protocol::GEAR_ARMOR_SHIFT
            } else {
                0
            },
            cargo_tier: if bandit.is_none() && saddled {
                (entity.standing >> tbg_world_protocol::STANDING_CARGO_SHIFT) & 0b11
            } else {
                0
            },
            on_foot,
            aim_at,
            weapon_id: if unarmed {
                UNARMED_SLOT
            } else {
                bandit.map_or(entity.weapon_id, |b| b.weapon_id)
            },
            action_seq: entity.action_seq,
            confirmed_shot: entity.confirmed_shot,
            appearance: bandit.map_or(entity.appearance, |b| match b.org {
                tbg_world_core::content::BanditOrg::AshClaw => 1,
                tbg_world_core::content::BanditOrg::IronFang => 2,
                tbg_world_core::content::BanditOrg::FrostCrown => 0,
            }),
            look: crate::game::roster::custom_look(
                entity.appearance,
                session
                    .as_deref()
                    .and_then(|session| session.sync.appearances().get(key.0, key.1)),
            ),
            attire: session
                .as_deref()
                .and_then(|session| session.sync.attires().get(key.0, key.1))
                .map(|(_, attire)| attire)
                .unwrap_or_default(),
            rider: entity.rider,
        };
        // ADR-0056: a dressed roster explorer renders as its preset on the parametric body,
        // the only body the wear modules are fitted to.
        let target = AvatarTarget {
            look: target.look.or_else(|| {
                target.attire.visible().then(|| {
                    crate::game::roster::dressed_look(entity.appearance, entity.local, &settings)
                })?
            }),
            ..target
        };
        let own_parked = session
            .as_deref()
            .and_then(|session| session.sync.own_parked())
            == Some(key);
        let style_pair = if saddled {
            let committed = frame.mount_styles.get(&key).copied().unwrap_or((0, 0));
            if (entity.local || own_parked)
                && let Some(preview) = stable.preview_style()
            {
                preview
            } else {
                committed
            }
        } else {
            (0, 0)
        };
        let style_target = crate::game::riders::MountStyleTarget {
            content_ref: entity.content_ref,
            skin: style_pair.0,
            saddle_skin: style_pair.1,
        };
        let asset_name = if on_foot && target.look.is_some() {
            Some(crate::appearance::BODY_ASSET)
        } else if on_foot {
            let look = crate::game::roster::visible(entity.appearance, entity.local, &settings);
            Some(look.id.as_str())
        } else {
            asset_for(registry, &game_catalog, entity.content_ref)
        };
        let Some(asset_name) = asset_name else {
            continue;
        };
        // A model swapped for another under the same lifetime is not a new arrival.
        let known = scene.avatars.contains_key(&key);
        if let Some(avatar) = scene.avatars.get(&key) {
            // An Evolution keeps the same model and grows it in place.
            if avatar.asset.as_str() == asset_name && avatar.local == entity.local {
                if let Ok(mut current) = targets.get_mut(avatar.entity) {
                    if on_foot && (current.look, current.attire) != (target.look, target.attire) {
                        wear(&mut commands, avatar.entity, &target);
                    }
                    *current = target;
                }
                if saddled {
                    if let Ok(mut current_style) = mount_styles.get_mut(avatar.entity) {
                        if *current_style != style_target {
                            *current_style = style_target;
                        }
                    } else {
                        commands.entity(avatar.entity).insert(style_target);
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
        if saddled {
            commands.entity(root).insert(style_target);
        }
        if on_foot {
            wear(&mut commands, root, &target);
        }
        if entity.local {
            commands.spawn((
                Mesh3d(assets.local_marker_mesh.clone()),
                MeshMaterial3d(assets.local_marker_material.clone()),
                Transform::from_xyz(0.0, 0.02, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                // The ring marks the explorer's place; it is not part of the traveller's body.
                crate::game::transit::Untouched,
                ChildOf(root),
            ));
        }
        // ADR-0061: a remote traveller set down on an arrival pad condenses out of light.
        let traveller = on_foot || ridden;
        if traveller && !entity.local && !known && crossings.came_by_gateway(target.position.xz()) {
            crate::game::transit::arrive(&mut commands, root);
        }
        scene.avatars.insert(
            key,
            Avatar {
                entity: root,
                asset,
                local: entity.local,
                poolable,
                traveller,
            },
        );
    }
}

/// ADR-0047/0048: an on-foot explorer of the parametric family wears its recipe and its pieces;
/// the runtime re-dresses it when a newer revision of either arrives.
fn wear(commands: &mut Commands, root: Entity, target: &AvatarTarget) {
    if let Some(look) = target.look {
        commands
            .entity(root)
            .insert((crate::appearance::AppearanceLook(look), target.attire));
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
    // ADR-0066: mounted Bandit NPCs ride authored dinosaur mounts by organization tier.
    if let Some(mount_asset) = match definition.key {
        "bandit-raider" | "bandit-raider-alpha" => Some("raptor_forest"),
        "bandit-pillager" | "bandit-pillager-alpha" => Some("carnotaurus_crimson"),
        "bandit-marauder" | "bandit-marauder-alpha" => Some("carnotaurus_obsidian"),
        _ => None,
    } {
        return Some(mount_asset);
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

/// Ground warnings last until the server's planted contact or charge release.
fn warning_shape(
    catalog: &GameCatalog,
    content_ref: u16,
    action: u8,
) -> Option<super::super::effects::Warning> {
    use super::super::effects::Warning;
    use tbg_world_protocol::{ACTION_BITE, ACTION_STOMP, ACTION_TAIL_SWEEP};
    let id = catalog.0.definition_id(content_ref)?;
    let (_, species) = catalog.0.species(id.key)?;
    let seconds = |ticks: u16| f32::from(ticks) / tbg_world_core::TICKS_PER_SECOND as f32;
    if action == super::super::effects::WINDUP {
        let charge = species.charge()?;
        return Some(Warning::Lane {
            length: (charge.step_cm * i32::from(charge.charge_ticks)) as f32 * CM_TO_METERS,
            width: 2.0 * species.footprint_half_extent_cm() as f32 * CM_TO_METERS,
            seconds: seconds(charge.windup_ticks),
        });
    }
    let contact = species.attack()?.contact?;
    let (cm, ticks) = match action {
        ACTION_STOMP | ACTION_BITE => (contact.primary_radius_cm, contact.primary_ticks),
        ACTION_TAIL_SWEEP => (contact.sweep_radius_cm, contact.sweep_ticks),
        _ => return None,
    };
    Some(Warning::Contact {
        radius: cm as f32 * CM_TO_METERS,
        seconds: seconds(ticks),
        action,
    })
}
