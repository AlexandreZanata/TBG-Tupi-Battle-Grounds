//! Attach and dynamically swap per-family saddles, body armor, seated humans, and Hunter's
//! Bag weapons.

use std::{collections::BTreeMap, sync::LazyLock};

use bevy::prelude::*;

use super::{AimTracker, Equipped, Seat, SeatedRider};
use crate::assets::{
    AssetCatalog, AssetId, AssetInstance, AttachedTo, AttachmentPose, spawn_asset,
};
use crate::game::{
    avatar::AvatarTarget,
    ik::RiderIkState,
    mount_profile::{MountProfile, WEAPONS},
    scene::Pooled,
    secondary_motion::SecondaryMotion,
};

// Equipment choices are packaged catalogs. Keep the validated IDs borrowed until an instance needs ownership.
static EQUIPMENT_IDS: LazyLock<BTreeMap<&'static str, AssetId>> = LazyLock::new(|| {
    crate::game::roster::entries()
        .iter()
        .map(|look| look.id.as_str())
        .chain([crate::appearance::BODY_ASSET])
        .chain(WEAPONS.iter().map(|weapon| weapon.asset_id))
        .chain(MountProfile::ALL.map(|mount| mount.saddle_asset))
        .chain([
            crate::game::mount_profile::RAPTOR_ADULT_SADDLE,
            crate::game::mount_profile::RAPTOR_ALPHA_SADDLE,
        ])
        .filter_map(|key| AssetId::parse(key).map(|id| (key, id)))
        .collect()
});

/// ECO05 body armor by public variant. Whether a variant fits the dinosaur is the registry's
/// rig check, never the asset's name: a variant without a fitted model is not drawn.
const BODY_ARMOR: [(u8, &str); 1] = [(1, "raptor_bone_barding")];

static ARMOR_IDS: LazyLock<BTreeMap<u8, AssetId>> = LazyLock::new(|| {
    BODY_ARMOR
        .iter()
        .filter_map(|(visual, key)| AssetId::parse(key).map(|id| (*visual, id)))
        .collect()
});

/// The armor asset to draw on `mount` for its row's variant, if the registry fits it there.
fn armor_for(catalog: &AssetCatalog, mount: &AssetId, visual: u8) -> Option<&'static AssetId> {
    let id = ARMOR_IDS.get(&visual)?;
    catalog
        .registry()?
        .check_attachment(mount, "saddle", id)
        .is_ok()
        .then_some(id)
}

/// Cached shared primitives for ADR-0057 mount commercial cargo packs (zero per-frame allocs).
pub(in crate::game) struct CargoPackAssets {
    crate_mesh: Handle<Mesh>,
    bundle_mesh: Handle<Mesh>,
    strap_mesh: Handle<Mesh>,
    wood_mat: Handle<StandardMaterial>,
    cloth_mat: Handle<StandardMaterial>,
    strap_mat: Handle<StandardMaterial>,
}

fn cargo_assets<'a>(
    cache: &'a mut Option<CargoPackAssets>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> &'a CargoPackAssets {
    cache.get_or_insert_with(|| CargoPackAssets {
        crate_mesh: meshes.add(Cuboid::new(0.24, 0.22, 0.34)),
        bundle_mesh: meshes.add(Capsule3d::new(0.11, 0.28)),
        strap_mesh: meshes.add(Cuboid::new(0.54, 0.04, 0.06)),
        wood_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.49, 0.34, 0.20),
            perceptual_roughness: 0.84,
            ..default()
        }),
        cloth_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.68, 0.56, 0.38),
            perceptual_roughness: 0.90,
            ..default()
        }),
        strap_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.16, 0.10),
            perceptual_roughness: 0.78,
            ..default()
        }),
    })
}

/// Attach/remove per-family saddles, riders, and active Hunter's Bag weapons as lifetimes change.
pub(in crate::game) fn equip(
    mut commands: Commands,
    catalog: Res<AssetCatalog>,
    settings: Res<crate::game::settings::SettingsState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cargo_cache: Local<Option<CargoPackAssets>>,
    avatars: Query<(Entity, &AvatarTarget, &AssetInstance, Option<&Equipped>), Without<Pooled>>,
) {
    let ids = &*EQUIPMENT_IDS;
    for (owner, target, instance, equipped) in &avatars {
        // Wild creatures never carry gear: skip the lookups below, which would change nothing.
        if equipped.is_none() && !(target.saddled || target.ridden || target.on_foot) {
            continue;
        }
        let look = crate::game::roster::visible(target.appearance, target.local, &settings);
        // ADR-0047: a custom look rides as the parametric family; its index follows the roster's.
        let (rider_key, choice) = match target.look {
            Some(_) => (
                crate::appearance::BODY_ASSET,
                crate::game::roster::entries().len(),
            ),
            None => (
                look.id.as_str(),
                crate::game::roster::entries()
                    .iter()
                    .position(|e| e.id == look.id)
                    .unwrap_or(0),
            ),
        };
        let profile = MountProfile::for_asset_id(instance.id.as_str());
        let fit = profile.fitted_saddle(target.scale);
        let weapon_id_asset = WEAPONS
            .get(usize::from(target.weapon_id))
            .and_then(|w| ids.get(w.asset_id));
        let (Some(rider_id), Some(saddle_id)) = (ids.get(rider_key), ids.get(fit)) else {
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

        // 1b. ECO05 body armor on the same socket, scaled with the animal like the saddle.
        let armor = target
            .saddled
            .then(|| armor_for(&catalog, &instance.id, target.armor))
            .flatten();
        let shown = armor.map_or(0, |_| target.armor);
        if after.armor_visual != shown
            && let Some(old) = after.armor.take()
        {
            commands.entity(old).despawn();
        }
        if after.armor.is_none()
            && let Some(id) = armor
        {
            let item = spawn_asset(&mut commands, id.clone(), Transform::IDENTITY);
            commands.entity(item).insert(AttachedTo {
                owner,
                socket: "saddle".to_owned(),
            });
            after.armor = Some(item);
        }
        after.armor_visual = shown;

        // 1c. ADR-0057 visual commercial cargo packs on `socket_saddle` scaled by 2-bit cargo_tier.
        let cargo_tier = if target.saddled { target.cargo_tier } else { 0 };
        if after.cargo_tier != cargo_tier
            && let Some(old) = after.cargo.take()
        {
            commands.entity(old).despawn();
        }
        if cargo_tier > 0 && after.cargo.is_none() {
            let assets = cargo_assets(&mut cargo_cache, &mut meshes, &mut materials);
            let root = commands
                .spawn((
                    Transform::from_xyz(0.0, 0.04, -0.18),
                    Visibility::Inherited,
                    AttachedTo {
                        owner,
                        socket: "saddle".to_owned(),
                    },
                ))
                .id();
            // Tier 1+: left & right leather saddlebags / cloth bundles.
            for side in [-1.0_f32, 1.0_f32] {
                commands.spawn((
                    Mesh3d(assets.bundle_mesh.clone()),
                    MeshMaterial3d(assets.cloth_mat.clone()),
                    Transform::from_xyz(side * 0.30, -0.05, 0.0)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                    ChildOf(root),
                ));
            }
            // Tier 2+: strapped wooden supply crates on each flank.
            if cargo_tier >= 2 {
                for side in [-1.0_f32, 1.0_f32] {
                    commands.spawn((
                        Mesh3d(assets.crate_mesh.clone()),
                        MeshMaterial3d(assets.wood_mat.clone()),
                        Transform::from_xyz(side * 0.34, 0.06, -0.06),
                        ChildOf(root),
                    ));
                }
                commands.spawn((
                    Mesh3d(assets.strap_mesh.clone()),
                    MeshMaterial3d(assets.strap_mat.clone()),
                    Transform::from_xyz(0.0, 0.16, -0.06),
                    ChildOf(root),
                ));
            }
            // Tier 3 (Heavy caravan load): top rear cargo bundle & lashings.
            if cargo_tier >= 3 {
                commands.spawn((
                    Mesh3d(assets.crate_mesh.clone()),
                    MeshMaterial3d(assets.wood_mat.clone()),
                    Transform::from_xyz(0.0, 0.22, -0.24).with_scale(Vec3::new(1.25, 0.92, 0.85)),
                    ChildOf(root),
                ));
                commands.spawn((
                    Mesh3d(assets.bundle_mesh.clone()),
                    MeshMaterial3d(assets.cloth_mat.clone()),
                    Transform::from_xyz(0.0, 0.34, -0.24)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    ChildOf(root),
                ));
            }
            after.cargo = Some(root);
        }
        after.cargo_tier = cargo_tier;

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
                after.seat = Some(seat);
                after.rider_human = Some(human);
                after.look = None;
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

        if let Some(human) = after.rider_human
            && (after.look, after.attire) != (target.look, target.attire)
            && let Some(look) = target.look
        {
            commands
                .entity(human)
                .insert((crate::appearance::AppearanceLook(look), target.attire));
            after.look = target.look;
            after.attire = target.attire;
        }

        if target.on_foot && equipped.is_none() {
            commands.entity(owner).insert((
                AimTracker::default(),
                SecondaryMotion {
                    active: true,
                    ..default()
                },
                RiderIkState::default(),
            ));
        }
        let visible_weapon = weapon_id_asset.filter(|_| target.ridden || target.on_foot);
        // ART-015: the profile says which hand carries the weapon and how it is slung.
        let carry = crate::game::presentation::profile::for_weapon(target.weapon_id);
        if (visible_weapon.is_none() || after.weapon_id != target.weapon_id)
            && let Some(old) = after.weapon.take()
        {
            commands.entity(old).despawn();
        }
        if after.weapon.is_none()
            && let Some(id) = visible_weapon
        {
            let new_weapon = spawn_asset(&mut commands, id.clone(), Transform::IDENTITY);
            commands.entity(new_weapon).insert(AttachedTo {
                owner: after.rider_human.unwrap_or(owner),
                socket: carry.primary_socket().to_owned(),
            });
            after.weapon = Some(new_weapon);
        }
        after.weapon_id = target.weapon_id;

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
                let (offset, direction, roll) = carry.stow;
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
                    socket: carry.primary_socket().into(),
                });
            }
        }
        after.stowed = stowed;

        if equipped.is_none() && target.on_foot
            || before.stowed != after.stowed
            || before.saddle != after.saddle
            || before.seat != after.seat
            || before.rider_human != after.rider_human
            || before.weapon != after.weapon
            || before.weapon_id != after.weapon_id
            || before.armor != after.armor
            || before.look != after.look
            || before.attire != after.attire
        {
            commands.entity(owner).insert(after);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::assets::{AssetId, Registry};

    #[test]
    fn eco05_the_registry_fits_the_barding_to_raptors_only() {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/registry.json"
        ))
        .unwrap();
        let registry = Registry::parse(&bytes).unwrap();
        let barding = AssetId::parse(super::BODY_ARMOR[0].1).unwrap();
        for raptor in ["raptor_forest", "raptor_forest_a", "raptor_forest_c"] {
            let owner = AssetId::parse(raptor).unwrap();
            assert_eq!(
                registry.check_attachment(&owner, "saddle", &barding),
                Ok(()),
                "{raptor}"
            );
        }
        let carnotaurus = AssetId::parse("carnotaurus_forest").unwrap();
        assert!(
            registry
                .check_attachment(&carnotaurus, "saddle", &barding)
                .is_err()
        );
    }
}
