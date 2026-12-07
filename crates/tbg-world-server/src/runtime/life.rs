//! Keep a defeated character fenced until its conditional PostgreSQL respawn write settles.

use std::{sync::atomic::Ordering, time::Duration};

use tbg_world_core::WorldState;
use tokio::time::Instant;

use crate::persistence::StoredCharacter;

use super::{CloseReason, DISCONNECT_GRACE, Owner, Resident, checkpoint::Location, detach};

/// ECO06: as long as the initiator's combat tag, so leaving mid-fight saves nobody.
pub(super) const COMBAT_RETENTION: Duration = Duration::from_secs(30);

impl Owner {
    pub(super) fn expire_combat_retention(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            if resident
                .combat_retained_until
                .is_some_and(|deadline| now >= deadline)
            {
                let _ = self.world.expire_detached_combat(resident.handle);
                resident.combat_retained_until = None;
            }
        }
    }

    pub(super) fn dispatch_respawns(&mut self, now: Instant) {
        if self.gate.draining.load(Ordering::Acquire) {
            return;
        }
        for (&character, resident) in &mut self.residents {
            if resident.transfer.is_some() {
                continue;
            }
            let Some((revision, pad)) = self.world.respawn_destination(resident.handle) else {
                continue;
            };
            if !resident.location.can_start_respawn(revision, now) {
                continue;
            }
            // Reserve the RegionBegin before the respawn location can commit.
            let slot = match resident.session.as_ref() {
                Some(session) => {
                    let Some(slot) = session.reserve_control() else {
                        continue;
                    };
                    Some(slot)
                }
                None => None,
            };
            if pad.region != resident.handle.region && resident.respawn_reservation.is_none() {
                let Ok(reservation) = self.world.reserve_character(pad.region, character) else {
                    continue;
                };
                resident.respawn_reservation = Some(reservation);
            }
            if resident
                .location
                .dispatch_respawn(&self.db, character, resident.handle, pad, now)
            {
                resident.respawn_control = slot;
            }
        }
    }
}

pub(super) fn finish_respawn(
    world: &mut WorldState,
    resident: &mut Resident,
    stored: StoredCharacter,
    now: Instant,
) -> bool {
    let slot = resident.respawn_control.take();
    let result = if let Some(destination) = resident.respawn_reservation.take() {
        world
            .move_reserved_character(
                resident.handle,
                destination,
                stored.revision,
                stored.position,
            )
            .map_err(|(error, reservation)| {
                resident.respawn_reservation = Some(reservation);
                error
            })
    } else {
        world.respawn_character(
            resident.handle,
            stored.character,
            stored.revision,
            stored.position,
        )
    };
    let Ok((handle, lease)) = result else {
        resident
            .location
            .fence_respawn(stored.region, stored.position, now);
        detach(world, resident, now, CloseReason::Detached);
        return false;
    };
    resident.handle = handle;
    resident.location = Location::new(&stored, now);
    resident.lawless.on_session_reattach();
    resident.discovery.on_session_reattach();
    let established = match (
        resident.session.as_mut(),
        lease,
        world.region(handle.region),
    ) {
        (Some(session), Some(lease), Some(region)) => slot
            .or_else(|| session.reserve_control())
            .is_some_and(|credit| session.establish_destination(lease, region.tick(), credit, now)),
        _ => false,
    };
    if !established {
        if let Some(lease) = lease {
            let _ = world.detach_control(lease);
        }
        detach(world, resident, now, CloseReason::Detached);
        resident.retired_at = Some(now + DISCONNECT_GRACE);
    }
    true
}
