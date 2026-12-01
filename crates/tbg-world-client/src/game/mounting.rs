//! Dismounting and mounting from the keyboard (ADR-0027).
//!
//! F while riding asks the server to dismount. F on foot walks to the left
//! side of the character's own parked mount and asks to mount once there.
//! The client remembers which parked mount is its own: the one that appears
//! where it stood when it landed on foot (rows carry no owner). The server
//! still decides both requests and their timing.

use bevy::{prelude::*, window::PrimaryWindow};
use tbg_world_core::{Position, content::DefinitionKind};
use tbg_world_protocol::EntityLife;

use super::{
    GameCatalog, Link, Session,
    orders::{Order, Orders},
    send,
    sync::ClientSync,
};

type EntityKey = (u64, u64);

#[derive(Resource, Default)]
pub(super) struct Mounting {
    /// The parked mount the local character left, once seen.
    own: Option<EntityKey>,
    /// Where the local character last rode, to recognise its parked mount.
    last_mounted_at: Option<Position>,
    /// A scripted press of F (profiling ride demo).
    pub requested: bool,
}

/// F rides or leaves the mount; a finished walk to the mount climbs on.
pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    catalog: Res<GameCatalog>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut mounting: ResMut<Mounting>,
    mut link: NonSendMut<Link>,
) {
    mounting.track(&session.sync, &catalog);
    let focused = window.single().is_ok_and(|window| window.focused);
    let pressed =
        (focused && keys.just_pressed(KeyCode::KeyF)) || std::mem::take(&mut mounting.requested);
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
            match mounting.own_parked(&session.sync) {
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

impl Mounting {
    fn track(&mut self, sync: &ClientSync, catalog: &GameCatalog) {
        match on_foot(sync, catalog) {
            Some(false) => {
                self.own = None;
                self.last_mounted_at = sync.local_position();
            }
            Some(true) if self.own.is_none() => {
                // The parked mount appears where the character last rode.
                let anchor = self.last_mounted_at.or(sync.local_position());
                self.own = anchor.and_then(|at| nearest_parked(sync, at, 150));
            }
            _ => {}
        }
        if self.own.is_some_and(|key| {
            sync.row(key)
                .is_none_or(|row| row.life != EntityLife::Parked)
        }) {
            self.own = None;
        }
    }

    /// The own parked mount, or after a reconnect the nearest parked one.
    fn own_parked(&self, sync: &ClientSync) -> Option<EntityKey> {
        self.own
            .or_else(|| nearest_parked(sync, sync.local_position()?, i64::MAX))
    }
}

/// Whether the local character walks on foot; `None` before the first view.
fn on_foot(sync: &ClientSync, catalog: &GameCatalog) -> Option<bool> {
    let row = sync.local_row()?;
    let kind = catalog.0.definition_id(row.content_ref)?.kind;
    Some(kind == DefinitionKind::Rider)
}

fn nearest_parked(sync: &ClientSync, at: Position, within_cm: i64) -> Option<EntityKey> {
    sync.rows()
        .filter(|row| row.life == EntityLife::Parked)
        .map(|row| {
            let dx = i64::from(row.x_cm) - i64::from(at.x_cm);
            let dz = i64::from(row.z_cm) - i64::from(at.z_cm);
            (
                (dx * dx + dz * dz).isqrt(),
                (row.entity_id, row.entity_generation),
            )
        })
        .filter(|(distance, _)| *distance <= within_cm)
        .min()
        .map(|(_, key)| key)
}
