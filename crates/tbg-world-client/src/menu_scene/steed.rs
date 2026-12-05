//! Onboarding staging (ADR-0049): the explorer sits on the chosen starter dinosaur, in its
//! fitted saddle, and holds the chosen weapon, so each choice shows on the stage as it is made.

use bevy::prelude::*;

use super::Portrait;
use crate::assets::{AnimationRequest, AssetId, AttachedTo, attach_equipment, spawn_asset};

/// The dinosaur the portrait rides: its model, its saddle, where the rider sits on it, and the
/// weapon in the rider's hand as `(model, socket)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Steed {
    pub mount: &'static str,
    pub saddle: &'static str,
    pub seat: Vec3,
    pub weapon: Option<(&'static str, &'static str)>,
}

/// The spawned dinosaur, turned by the stage instead of the portrait while it is ridden.
#[derive(Component)]
pub(super) struct Ridden {
    mount: &'static str,
    saddle: &'static str,
}

/// The portrait sits on a [`Ridden`] dinosaur; its transform is the seat's, not the stage's.
#[derive(Component)]
pub(super) struct Seated;

/// The weapon model in the seated portrait's hand.
#[derive(Component)]
pub(super) struct Held {
    model: &'static str,
    owner: Entity,
}

/// Keeps the stage's dinosaur, seat and weapon in step with the requested [`Steed`]. A changed
/// dinosaur is replaced with the portrait seated on it; the menu scene then brings a fresh
/// portrait back, and it is seated on the new one.
pub(super) fn ride(
    mut commands: Commands,
    view: Res<super::PortraitLook>,
    ridden: Query<(Entity, &Ridden)>,
    portrait: Query<(Entity, Has<Seated>), With<Portrait>>,
    held: Query<(Entity, &Held)>,
) {
    let want = view.steed.as_ref();
    let mut kept = None;
    for (entity, steed) in &ridden {
        if want.is_some_and(|want| want.mount == steed.mount && want.saddle == steed.saddle) {
            kept = Some(entity);
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Some(want) = want else {
        return;
    };
    let Some(mount) = kept.or_else(|| saddle_up(&mut commands, want)) else {
        return;
    };
    let Ok((rider, seated)) = portrait.single() else {
        return;
    };
    if seated && kept.is_none() {
        // That portrait sat on the dinosaur just replaced and leaves with it.
        return;
    }
    if !seated {
        seat(&mut commands, mount, rider, want.seat);
    }
    hold(&mut commands, rider, want.weapon, &held);
}

fn saddle_up(commands: &mut Commands, want: &Steed) -> Option<Entity> {
    let mount = spawn_asset(commands, AssetId::parse(want.mount)?, Transform::IDENTITY);
    commands.entity(mount).insert((
        Ridden {
            mount: want.mount,
            saddle: want.saddle,
        },
        AnimationRequest::looping("idle"),
    ));
    if let Some(saddle) = AssetId::parse(want.saddle) {
        let saddle = spawn_asset(commands, saddle, Transform::IDENTITY);
        commands.entity(saddle).insert(AttachedTo {
            owner: mount,
            socket: "saddle".to_owned(),
        });
    }
    Some(mount)
}

/// The rider on the mount's rider socket at the play seat, in the riding idle.
fn seat(commands: &mut Commands, mount: Entity, rider: Entity, at: Vec3) {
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
    commands.entity(rider).insert((
        Seated,
        ChildOf(seat),
        Transform::from_translation(at),
        AnimationRequest::looping("ride_idle"),
    ));
}

fn hold(
    commands: &mut Commands,
    rider: Entity,
    want: Option<(&'static str, &'static str)>,
    held: &Query<(Entity, &Held)>,
) {
    let mut holding = false;
    for (entity, weapon) in held {
        if weapon.owner == rider && want.is_some_and(|(model, _)| model == weapon.model) {
            holding = true;
        } else {
            commands.entity(entity).despawn();
        }
    }
    if let (false, Some((model, socket))) = (holding, want)
        && let Some(id) = AssetId::parse(model)
    {
        let weapon = attach_equipment(commands, rider, socket, id);
        commands.entity(weapon).insert(Held {
            model,
            owner: rider,
        });
    }
}
