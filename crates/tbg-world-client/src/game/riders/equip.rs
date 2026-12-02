//! Attach and dynamically swap per-family saddles, seated humans, and Hunter's Bag weapons.

use std::{collections::BTreeMap, sync::LazyLock};

use bevy::prelude::*;

use super::{AimTracker, Equipped, Seat, SeatedRider};
use crate::assets::{AssetId, AssetInstance, AttachedTo, AttachmentPose, spawn_asset};
use crate::game::{
    avatar::AvatarTarget,
    ik::RiderIkState,
    mount_profile::{MountProfile, WEAPONS, weapon_profile},
    scene::Pooled,
    secondary_motion::SecondaryMotion,
};

// Equipment choices are packaged catalogs. Keep the validated IDs borrowed until an instance needs ownership.
static EQUIPMENT_IDS: LazyLock<BTreeMap<&'static str, AssetId>> = LazyLock::new(|| {
    let saddles = [
        MountProfile::RAPTOR,
        MountProfile::CARNOTAURUS,
        MountProfile::ANKYLOSAURUS,
    ];
    crate::game::roster::entries()
        .iter()
        .map(|look| look.id.as_str())
        .chain(WEAPONS.iter().map(|weapon| weapon.asset_id))
        .chain(saddles.map(|mount| mount.saddle_asset))
        .chain([
            crate::game::mount_profile::RAPTOR_ADULT_SADDLE,
            crate::game::mount_profile::RAPTOR_ALPHA_SADDLE,
        ])
        .filter_map(|key| AssetId::parse(key).map(|id| (key, id)))
        .collect()
});

/// Attach/remove per-family saddles, riders, and active Hunter's Bag weapons as lifetimes change.
pub(in crate::game) fn equip(
    mut commands: Commands,
    settings: Res<crate::game::settings::SettingsState>,
    avatars: Query<(Entity, &AvatarTarget, &AssetInstance, Option<&Equipped>), Without<Pooled>>,
) {
    let ids = &*EQUIPMENT_IDS;
    for (owner, target, instance, equipped) in &avatars {
        let look = crate::game::roster::visible(target.appearance, target.local, &settings);
        let choice = crate::game::roster::entries()
            .iter()
            .position(|e| e.id == look.id)
            .unwrap_or(0);
        let profile = MountProfile::for_asset_id(instance.id.as_str());
        let fit = profile.fitted_saddle(target.scale);
        let weapon_cfg = weapon_profile(target.weapon_id);
        let (Some(rider_id), Some(saddle_id), Some(weapon_id_asset)) = (
            ids.get(look.id.as_str()),
            ids.get(fit),
            ids.get(weapon_cfg.asset_id),
        ) else {
            continue;
        };

        let before = equipped.copied().unwrap_or_default();
        let mut after = before;
        if target.ridden && after.appearance != choice {
            if let Some(old) = after.weapon.take() {
                commands.entity(old).despawn();
            }
            if let Some(seat) = after.seat.take() {
                commands.entity(seat).despawn();
            }
            after.rider_human = None;
        }
        after.appearance = choice;

        // 1. Mount-specific fitted saddle on `socket_saddle`.
        if after.saddle_fit != Some(fit)
            && let Some(old) = after.saddle.take()
        {
            commands.entity(old).despawn();
        }
        match (target.saddled, after.saddle) {
            (true, None) => {
                let item = spawn_asset(&mut commands, saddle_id.clone(), Transform::IDENTITY);
                commands.entity(item).insert(crate::assets::AttachedTo {
                    owner,
                    socket: "saddle".to_owned(),
                });
                after.saddle = Some(item);
                after.saddle_fit = Some(fit);
            }
            (false, Some(item)) => {
                commands.entity(item).despawn();
                after.saddle = None;
                after.saddle_fit = None;
            }
            _ => {}
        }

        // 2. Seated human at `socket_rider` with SecondaryMotion, AimTracker, and RiderIkState.
        match (target.ridden, after.seat) {
            (true, None) => {
                let seat = commands
                    .spawn((
                        Seat,
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        crate::assets::AttachedTo {
                            owner,
                            socket: "rider".to_owned(),
                        },
                    ))
                    .id();
                let human = spawn_asset(&mut commands, rider_id.clone(), Transform::IDENTITY);
                commands.entity(human).insert((
                    SeatedRider::default(),
                    AimTracker::default(),
                    SecondaryMotion::default(),
                    RiderIkState::default(),
                    ChildOf(seat),
                ));
                let weapon =
                    spawn_asset(&mut commands, weapon_id_asset.clone(), Transform::IDENTITY);
                commands.entity(weapon).insert(crate::assets::AttachedTo {
                    owner: human,
                    socket: "weapon_right".to_owned(),
                });
                after.seat = Some(seat);
                after.rider_human = Some(human);
                after.weapon = Some(weapon);
                after.weapon_id = target.weapon_id;
            }
            (false, Some(seat)) => {
                if let Some(weapon) = after.weapon.take() {
                    commands.entity(weapon).despawn();
                }
                commands.entity(seat).despawn();
                after.seat = None;
                after.rider_human = None;
            }
            _ => {}
        }

        // 3. On-foot weapon + trackers directly on the humanoid avatar.
        if target.on_foot {
            if after.weapon.is_none() {
                let weapon =
                    spawn_asset(&mut commands, weapon_id_asset.clone(), Transform::IDENTITY);
                commands.entity(weapon).insert(crate::assets::AttachedTo {
                    owner,
                    socket: "weapon_right".to_owned(),
                });
                commands.entity(owner).insert((
                    AimTracker::default(),
                    SecondaryMotion {
                        active: true,
                        ..default()
                    },
                    RiderIkState::default(),
                ));
                after.weapon = Some(weapon);
                after.weapon_id = target.weapon_id;
            }
        } else if !target.ridden
            && let Some(weapon) = after.weapon.take()
        {
            commands.entity(weapon).despawn();
        }

        // 4. Live weapon swap when the player equips another weapon from the Hunter's Bag!
        if (target.ridden || target.on_foot)
            && after.weapon.is_some()
            && after.weapon_id != target.weapon_id
        {
            if let Some(old_weapon) = after.weapon.take() {
                commands.entity(old_weapon).despawn();
            }
            let weapon_owner = if target.ridden {
                after.rider_human.unwrap_or(owner)
            } else {
                owner
            };
            let new_weapon =
                spawn_asset(&mut commands, weapon_id_asset.clone(), Transform::IDENTITY);
            commands
                .entity(new_weapon)
                .insert(crate::assets::AttachedTo {
                    owner: weapon_owner,
                    socket: "weapon_right".to_owned(),
                });
            after.weapon = Some(new_weapon);
            after.weapon_id = target.weapon_id;
        }

        // A rider needs both hands to climb. The same equipped weapon goes on the
        // back for the authored transition and returns to the grip at its endpoint.
        let stowed = matches!(
            target.action,
            crate::game::sync::ACTION_MOUNTING | crate::game::sync::ACTION_DISMOUNTING
        );
        if (stowed != before.stowed || after.weapon != before.weapon)
            && let Some(weapon) = after.weapon
        {
            let mut gear = commands.entity(weapon);
            let weapon_owner = after.rider_human.unwrap_or(owner);
            if stowed {
                let pack_depth = if after.appearance == 1 { 0.18 } else { 0.085 };
                let (offset, direction, roll) = match target.weapon_id {
                    3 => (
                        Vec3::new(-0.17, -0.14, -0.01),
                        Vec3::new(0.48, 0.88, 0.0),
                        0.0,
                    ),
                    4 => (
                        Vec3::new(-0.20, -0.08, -0.10),
                        Vec3::new(0.80, 0.10, 0.0),
                        0.70,
                    ),
                    5 => (
                        Vec3::new(-0.20, -0.32, -0.08),
                        Vec3::new(0.54, 0.84, 0.02),
                        0.0,
                    ),
                    _ => (
                        Vec3::new(-0.13, -0.23, 0.0),
                        Vec3::new(0.39, 0.92, 0.0),
                        0.0,
                    ),
                };
                let sling = Transform::from_translation(offset - Vec3::Z * pack_depth)
                    .with_rotation(
                        Quat::from_rotation_arc(Vec3::Z, direction.normalize())
                            * Quat::from_rotation_z(roll),
                    );
                gear.insert((
                    AttachedTo {
                        owner: weapon_owner,
                        socket: "back".into(),
                    },
                    AttachmentPose(sling),
                ));
            } else {
                gear.remove::<AttachmentPose>().insert(AttachedTo {
                    owner: weapon_owner,
                    socket: "weapon_right".into(),
                });
            }
        }
        after.stowed = stowed;

        if before.stowed != after.stowed
            || before.saddle != after.saddle
            || before.seat != after.seat
            || before.rider_human != after.rider_human
            || before.weapon != after.weapon
            || before.weapon_id != after.weapon_id
        {
            commands.entity(owner).insert(after);
        }
    }
}
