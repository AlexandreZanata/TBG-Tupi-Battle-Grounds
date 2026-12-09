//! The world's door to the Ancestral Arena: one leased request at a time, routed to the
//! region that owns the explorer (ADR-0070).

use super::WorldState;
use crate::region::{ArenaRefusal, ArenaStatus, BoutKind};
use crate::{CharacterId, ControlLease, EntityHandle};

/// One arena request from an explorer in control of its character.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArenaRequest {
    /// Step onto the free field (or be cleared to, when standing at its edge).
    Enter,
    /// Leave the field and any clearance: back to the nearest preparation point.
    Leave,
    /// Challenge an explorer in this region.
    Invite { to: CharacterId, kind: BoutKind },
    /// Accept a challenge; a group bout carries both leaders' rosters from the server.
    Accept {
        invite: u32,
        rosters: Option<[Vec<CharacterId>; 2]>,
    },
    /// Decline a challenge received or withdraw one sent.
    Dismiss { invite: u32 },
    /// Welcome or refuse challenges.
    SetInvites { accepting: bool },
}

impl WorldState {
    /// Apply one arena request. `Ok` carries the invitation or bout id it created, if any.
    pub fn arena_request(
        &mut self,
        lease: ControlLease,
        request: ArenaRequest,
    ) -> Result<Option<u32>, ArenaRefusal> {
        let handle = lease.entity();
        let region = self
            .owning_region(handle)
            .map_err(|_| ArenaRefusal::NotHere)?;
        if region.character_control(handle).ok().flatten() != Some(lease) {
            return Err(ArenaRefusal::NotHere);
        }
        match request {
            ArenaRequest::Enter => region.arena_enter(handle).map(|()| None),
            ArenaRequest::Leave => region.arena_leave(handle).map(|()| None),
            ArenaRequest::Invite { to, kind } => region.arena_invite(handle, to, kind).map(Some),
            ArenaRequest::Accept { invite, rosters } => {
                region.arena_accept(handle, invite, rosters).map(Some)
            }
            ArenaRequest::Dismiss { invite } => region.arena_dismiss(handle, invite).map(|()| None),
            ArenaRequest::SetInvites { accepting } => {
                region.arena_set_invites(handle, accepting).map(|()| None)
            }
        }
    }

    /// The arena as `viewer` sees it, where its region has one.
    pub fn arena_status(&self, viewer: EntityHandle) -> Option<ArenaStatus> {
        self.region(viewer.region)?.arena_status(viewer)
    }
}
