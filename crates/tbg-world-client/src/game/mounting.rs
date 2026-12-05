//! Dismounting and mounting from the keyboard (ADR-0027).
//!
//! F while riding asks the server to dismount. F on foot walks to the left
//! side of the character's own parked mount and asks to mount once there.
//! Snapshots identify the owned parked mount within the recipient's current AOI.
//! The server decides both requests and their timing.

use bevy::{prelude::*, window::PrimaryWindow};
use tbg_world_core::content::DefinitionKind;

use super::{
    GameCatalog, Link, Session,
    orders::{Order, Orders},
    send,
    settings::SettingsState,
    sync::ClientSync,
};

#[derive(Resource, Default)]
pub(super) struct Mounting {
    /// A scripted press of F (profiling ride demo).
    pub requested: bool,
}

/// F rides or leaves the mount; a finished walk to the mount climbs on.
pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut mounting: ResMut<Mounting>,
    mut link: NonSendMut<Link>,
) {
    let focused = window.single().is_ok_and(|window| window.focused);
    let pressed = (focused && !settings.open && keys.just_pressed(KeyCode::KeyF))
        || std::mem::take(&mut mounting.requested);
    let ready = orders.mount_ready && matches!(orders.order, Order::MountAt(_));
    if !pressed && !ready {
        return;
    }
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let now = session.clock.elapsed();
    let request = match on_foot(&session.sync, &catalog) {
        Some(false) if pressed => Some(false),
        Some(true) if ready => Some(true),
        Some(true) => {
            match session.sync.own_parked() {
                Some(key) => orders.give(Order::MountAt(key)),
                None => debug!("No parked mount of ours is in view"),
            }
            None
        }
        _ => None,
    };
    if let Some(mount) = request
        && let Some(message) = session.sync.prepare_ride(mount, now)
    {
        orders.cancel();
        send(&mut session.sync, &catalog.0, connection, &message, now);
    }
}

/// Whether the local character walks on foot; `None` before the first view.
fn on_foot(sync: &ClientSync, catalog: &GameCatalog) -> Option<bool> {
    let row = sync.local_row()?;
    let kind = catalog.0.definition_id(row.content_ref)?.kind;
    Some(kind == DefinitionKind::Rider)
}
