//! Opens the update notice when the server refuses this client's wire version, and closes it
//! once a connection is live again.

use super::{ClientStatus, GameFrame, transport::CloseCause};
use crate::desktop_update::Gate;
use bevy::prelude::*;

/// A closed link whose cause was the version check, not a dropped connection.
fn refused(status: ClientStatus) -> bool {
    matches!(
        status,
        ClientStatus::Closed(reason)
            if CloseCause::all_from_label(reason) == Some(CloseCause::VersionMismatch)
    )
}

/// Reads the status only; the gate is written when its state has to change.
pub(super) fn watch(frame: Res<GameFrame>, mut gate: ResMut<Gate>) {
    if refused(frame.status) {
        if !gate.is_required() {
            gate.require();
        }
    } else if gate.is_required() && matches!(frame.status, ClientStatus::Active) {
        gate.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn step(world: &mut World, status: ClientStatus) {
        world.resource_mut::<GameFrame>().status = status;
        world.run_system_once(watch).unwrap();
    }

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<GameFrame>();
        world.insert_resource(Gate::new_for_test(true));
        world
    }

    #[test]
    fn a_version_refusal_opens_the_notice_until_the_connection_is_active() {
        let mut world = world();
        step(&mut world, ClientStatus::Connecting);
        assert!(!world.resource::<Gate>().is_open());

        step(
            &mut world,
            ClientStatus::Closed(CloseCause::VersionMismatch.label()),
        );
        assert!(world.resource::<Gate>().is_required());

        // A reconnect that has not succeeded yet keeps the notice open: no flicker per attempt.
        step(&mut world, ClientStatus::Connecting);
        assert!(world.resource::<Gate>().is_required());

        step(&mut world, ClientStatus::Active);
        assert!(!world.resource::<Gate>().is_open());
    }

    #[test]
    fn other_closures_never_open_it() {
        for cause in [
            CloseCause::PeerClosed,
            CloseCause::Protocol,
            CloseCause::TimedOut,
            CloseCause::Unavailable,
            CloseCause::Draining,
        ] {
            let mut world = world();
            step(&mut world, ClientStatus::Closed(cause.label()));
            assert!(!world.resource::<Gate>().is_open(), "{cause:?}");
        }
    }
}
