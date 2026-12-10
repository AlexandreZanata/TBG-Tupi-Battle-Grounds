//! Onboarding staging (ADR-0049): the explorer sits on the chosen starter dinosaur, in its
//! fitted saddle, and holds the chosen weapon, so each choice shows on the stage as it is made.

use bevy::prelude::*;

use super::Portrait;
use crate::{
    appearance::BodyMetrics,
    assets::{
        AnimationRequest, AssetCatalog, AssetId, AttachedTo, Registry, attach_equipment,
        spawn_asset,
    },
    game::{preview_pose, starter_seat, starter_steed},
};

/// The offered mount definition and the weapon in the rider's hand as `(model, socket)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Steed {
    pub mount_key: &'static str,
    pub weapon: Option<(&'static str, &'static str)>,
}

/// The spawned dinosaur, turned by the stage instead of the portrait while it is ridden.
#[derive(Component)]
pub(super) struct Ridden {
    mount_key: &'static str,
    seat_offset: Vec3,
    saddle: Entity,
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
    catalog: Res<AssetCatalog>,
    ridden: Query<(Entity, &Ridden, &crate::assets::AssetInstance)>,
    mut portrait: Query<
        (Entity, Has<Seated>, Option<&BodyMetrics>, &mut Transform),
        With<Portrait>,
    >,
    held: Query<(Entity, &Held)>,
) {
    let want = view.steed.as_ref();
    let mut kept = None;
    for (entity, steed, asset) in &ridden {
        if want.is_some_and(|want| want.mount_key == steed.mount_key) {
            kept = Some((entity, steed.saddle, steed.seat_offset, &asset.id));
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Some(want) = want else {
        return;
    };
    let Some((mount, saddle, offset, model)) =
        kept.or_else(|| saddle_up(&mut commands, catalog.registry()?, want))
    else {
        return;
    };
    let Ok((rider, seated, metrics, mut transform)) = portrait.single_mut() else {
        return;
    };
    if seated && kept.is_none() {
        // That portrait sat on the dinosaur just replaced and leaves with it.
        return;
    }
    let fitted = starter_seat(offset, metrics);
    if seated {
        transform.set_if_neq(fitted);
    } else {
        seat(&mut commands, mount, rider, fitted);
        preview_pose(&mut commands, rider, model, saddle);
    }
    hold(&mut commands, rider, want.weapon, &held);
}

fn saddle_up<'a>(
    commands: &mut Commands,
    registry: &'a Registry,
    want: &Steed,
) -> Option<(Entity, Entity, Vec3, &'a AssetId)> {
    let (model, saddle, seat_offset) = starter_steed(registry, want.mount_key)?;
    let saddle_id = AssetId::parse(saddle)?;
    let mount = spawn_asset(commands, model.clone(), Transform::IDENTITY);
    let saddle = spawn_asset(commands, saddle_id, Transform::IDENTITY);
    commands.entity(saddle).insert(AttachedTo {
        owner: mount,
        socket: "saddle".to_owned(),
    });
    commands.entity(mount).insert((
        Ridden {
            mount_key: want.mount_key,
            seat_offset,
            saddle,
        },
        AnimationRequest::looping("idle"),
    ));
    Some((mount, saddle, seat_offset, model))
}

/// The rider on the mount's rider socket at the play seat, in the riding idle.
fn seat(commands: &mut Commands, mount: Entity, rider: Entity, at: Transform) {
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
        at,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0047 and ADR-0049 (C011-I07, C022-I06).
    #[test]
    fn mounted_preview_uses_live_starter_assets_and_custom_seat() {
        let registry = Registry::parse(include_bytes!("../../../../assets/registry.json")).unwrap();
        let taller = BodyMetrics {
            scale: 1.12,
            pelvis_factor: 1.18,
            ..default()
        };
        for (key, expected_saddle) in [
            ("starter-mount", "raptor_saddle"),
            ("parasaurolophus", "parasaurolophus_saddle"),
            ("triceratops", "triceratops_saddle"),
        ] {
            let (model, saddle, offset) = starter_steed(&registry, key).unwrap();
            assert_eq!(Some(model), registry.presenting("mount", key));
            assert_eq!(saddle, expected_saddle);
            assert!(registry.get(&AssetId::parse(saddle).unwrap()).is_some());
            assert!(
                starter_seat(offset, Some(&taller)).translation.y
                    < starter_seat(offset, None).translation.y
            );
        }
    }
}
