//! Challenges between explorers in the arena region: invite, accept, decline, withdraw,
//! and the switch that refuses challenges altogether (ADR-0070). No global matchmaking.

use super::entry::later;
use super::{ArenaInvite, ArenaRefusal, BoutKind, MAX_INCOMING_INVITES, MAX_INVITES};
use crate::region::{RegionState, Reputation};
use crate::{CharacterId, EntityHandle};

impl RegionState {
    /// Challenge `to` to a duel or, leader to leader, to a group bout. A repeated challenge
    /// to the same explorer renews the earlier one.
    pub fn arena_invite(
        &mut self,
        from: EntityHandle,
        to: CharacterId,
        kind: BoutKind,
    ) -> Result<u32, ArenaRefusal> {
        let tuning = self
            .definition
            .arena()
            .ok_or(ArenaRefusal::NoArena)?
            .tuning();
        let inviter = self.arena_ready(from)?;
        if inviter == to {
            return Err(ArenaRefusal::InvalidSides);
        }
        let target = *self.characters.get(&to).ok_or(ArenaRefusal::NotHere)?;
        let invitee = self
            .entity(target)
            .and_then(|e| e.character())
            .map_err(|_| ArenaRefusal::NotHere)?;
        if self.arena.invites_off.contains(&to) {
            return Err(ArenaRefusal::InvitesOff);
        }
        if invitee.arena.as_ref().is_some_and(|a| a.bout.is_some()) {
            return Err(ArenaRefusal::Busy);
        }
        if invitee.standing.reputation == Reputation::Fugitive {
            return Err(ArenaRefusal::Fugitive);
        }
        let expires = later(self.tick, tuning.invite_ticks());
        if let Some(invite) = self
            .arena
            .invites
            .iter_mut()
            .find(|i| i.from == inviter && i.to == to)
        {
            invite.kind = kind;
            invite.expires = expires;
            let id = invite.id;
            self.arena.touch();
            return Ok(id);
        }
        let incoming = self.arena.invites.iter().filter(|i| i.to == to).count();
        if self.arena.invites.len() >= MAX_INVITES || incoming >= MAX_INCOMING_INVITES {
            return Err(ArenaRefusal::Capacity);
        }
        let id = self.arena.allocate_id();
        self.arena.invites.push(ArenaInvite {
            id,
            kind,
            from: inviter,
            to,
            expires,
        });
        self.arena.touch();
        Ok(id)
    }

    /// Accept a challenge addressed to `handle`. A duel needs nothing more; a group bout
    /// takes the two leaders' rosters, which must name the inviter first on side 0 and the
    /// invitee first on side 1 (the server builds them from the leaders' parties).
    pub fn arena_accept(
        &mut self,
        handle: EntityHandle,
        invite: u32,
        rosters: Option<[Vec<CharacterId>; 2]>,
    ) -> Result<u32, ArenaRefusal> {
        if self.definition.arena().is_none() {
            return Err(ArenaRefusal::NoArena);
        }
        let me = self.arena_ready(handle)?;
        let found = self
            .arena
            .invites
            .iter()
            .find(|i| i.id == invite && i.to == me && self.tick < i.expires)
            .copied()
            .ok_or(ArenaRefusal::UnknownInvite)?;
        let sides = match (found.kind, rosters) {
            (BoutKind::Duel, _) => [vec![found.from], vec![found.to]],
            (BoutKind::Group, Some(sides))
                if sides[0].first() == Some(&found.from) && sides[1].first() == Some(&found.to) =>
            {
                sides
            }
            (BoutKind::Group, _) => return Err(ArenaRefusal::InvalidSides),
        };
        let id = self.start_bout(found.kind, sides)?;
        self.arena.invites.retain(|i| i.id != invite);
        self.arena.touch();
        Ok(id)
    }

    /// Decline a challenge addressed to `handle`, or withdraw one it sent.
    pub fn arena_dismiss(&mut self, handle: EntityHandle, invite: u32) -> Result<(), ArenaRefusal> {
        if self.definition.arena().is_none() {
            return Err(ArenaRefusal::NoArena);
        }
        let me = self
            .entity(handle)
            .and_then(|e| e.character())
            .map_err(|_| ArenaRefusal::NotHere)?
            .id;
        let before = self.arena.invites.len();
        self.arena
            .invites
            .retain(|i| !(i.id == invite && (i.to == me || i.from == me)));
        if self.arena.invites.len() == before {
            return Err(ArenaRefusal::UnknownInvite);
        }
        self.arena.touch();
        Ok(())
    }

    /// Refuse or welcome challenges. Refusing also clears the challenges waiting for `handle`.
    pub fn arena_set_invites(
        &mut self,
        handle: EntityHandle,
        accepting: bool,
    ) -> Result<(), ArenaRefusal> {
        if self.definition.arena().is_none() {
            return Err(ArenaRefusal::NoArena);
        }
        let me = self
            .entity(handle)
            .and_then(|e| e.character())
            .map_err(|_| ArenaRefusal::NotHere)?
            .id;
        let changed = if accepting {
            self.arena.invites_off.remove(&me)
        } else {
            self.arena.invites.retain(|i| i.to != me);
            self.arena.invites_off.insert(me)
        };
        if changed {
            self.arena.touch();
        }
        Ok(())
    }
}
