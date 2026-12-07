//! Pose Lab mounted rest (rider rest diagnosis): seat a lab subject on a mount with its fitted
//! saddle and drive its support hand the way `riders::pose` does in play, so the seated rest pose,
//! and its fade from a stroke, can be captured and measured without a server.

use bevy::prelude::*;

use super::ik::{OffhandTarget, RiderIkState};
use super::mount_profile::MountProfile;
use super::presentation::profile::{self, RestSupport};
use super::riders::{AimTracker, SEAT};
use super::secondary_motion::AnimLodTier;
use crate::assets::{AnimationRequest, AssetId, AttachedTo, attach_equipment, spawn_asset};

/// A rider the lab seated: `bare` keeps the support hand off the saddle horn, to show the clip alone.
#[derive(Component)]
pub(crate) struct LabSeat {
    bare: bool,
}

/// What a seated subject holds.
pub(crate) struct Seating<'a> {
    pub mount: &'a AssetId,
    pub rider: &'a AssetId,
    /// `(socket, weapon)` put in the rider's hand, as `--attach` gives it.
    pub weapon: Option<&'a (String, AssetId)>,
    pub bare: bool,
    /// The rider's clip: a riding walk or run walks or runs the mount too.
    pub animation: Option<&'a str>,
}

/// Spawn the mount at `base` with the saddle play fits to an unscaled animal, and a rider at the
/// seat play gives it (`riders::pose`). Returns `(mount, rider)`; despawning the mount takes all.
pub(crate) fn seat(
    commands: &mut Commands,
    seating: &Seating,
    base: Transform,
) -> Option<(Entity, Entity)> {
    let profile = MountProfile::for_asset_id(seating.mount.as_str());
    let saddle_id = AssetId::parse(profile.fitted_saddle(1.0))?;
    let mount = spawn_asset(commands, seating.mount.clone(), base);
    let gait = super::lab_motion::lab_gait(seating.animation);
    let clip = match (gait.moving > 0.5, gait.run > 0.5) {
        (false, _) => "idle",
        (true, false) => "walk",
        (true, true) => "run",
    };
    commands
        .entity(mount)
        .insert(AnimationRequest::looping(clip));
    let saddle = spawn_asset(commands, saddle_id, Transform::IDENTITY);
    commands.entity(saddle).insert(AttachedTo {
        owner: mount,
        socket: "saddle".to_owned(),
    });
    let seat = commands
        .spawn((
            Transform::IDENTITY,
            Visibility::Hidden,
            AttachedTo {
                owner: mount,
                socket: "rider".to_owned(),
            },
        ))
        .id();
    let rider = spawn_asset(
        commands,
        seating.rider.clone(),
        Transform::from_translation(profile.seat_offset - SEAT),
    );
    let mut state = RiderIkState::default();
    // The player's own rider: every frame solved, as play does for the local avatar.
    state.lod = AnimLodTier::Local;
    state.saddle_entity = Some(saddle);
    state.profile = Some(profile);
    state.gait = gait;
    if let Some((socket, weapon)) = seating.weapon {
        let held = attach_equipment(commands, rider, socket, weapon.clone());
        state.weapon_entity = Some(held);
        state.weapon_id = super::lab_motion::weapon_id(weapon);
    }
    commands.entity(rider).insert((
        state,
        AimTracker::default(),
        LabSeat { bare: seating.bare },
        ChildOf(seat),
    ));
    Some((mount, rider))
}

/// The support hand as `riders::pose` drives it: on the forend while a stroke runs, at rest where
/// the weapon's seated rest puts it (the saddle horn unless it says otherwise).
pub(super) fn hold_seat(mut riders: Query<(&LabSeat, &mut RiderIkState)>) {
    for (seat, mut ik) in &mut riders {
        ik.leg_target_weight = if seat.bare { 0.0 } else { 1.0 };
        let support = profile::for_weapon(ik.weapon_id)
            .rest
            .mode(true)
            .filter(|_| ik.weapon_entity.is_some())
            .map_or(RestSupport::Horn, |m| m.support);
        (ik.offhand_target, ik.offhand_target_weight) = if seat.bare {
            (OffhandTarget::None, 0.0)
        } else if ik.stroke.is_some() || support == RestSupport::Weapon {
            (OffhandTarget::WeaponForend, 1.0)
        } else if support == RestSupport::Free {
            (OffhandTarget::None, 0.0)
        } else {
            (OffhandTarget::SaddleHorn, 0.85)
        };
    }
}
