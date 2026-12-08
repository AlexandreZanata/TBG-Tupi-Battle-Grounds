//! `IntentKind::Arena` at the trust boundary (`ADR-0070`): the request names only the acting
//! explorer's lease, an explorer id and an invitation id. Group rosters come from the server's
//! own party records, never from the client. Every answer carries a fresh arena view.

use tbg_world_core::{ArenaRefusal, ArenaRequest, BoutKind, CharacterId, ControlLease, RegionId};
use tbg_world_protocol::{ArenaAction, ArenaResult, ResultCode};
use tokio::time::Instant;

use crate::runtime::Owner;

fn result_of(refusal: ArenaRefusal) -> ArenaResult {
    match refusal {
        ArenaRefusal::NoArena => ArenaResult::NoArena,
        ArenaRefusal::NotHere => ArenaResult::NotHere,
        ArenaRefusal::InCombat => ArenaResult::InCombat,
        ArenaRefusal::Busy => ArenaResult::Busy,
        ArenaRefusal::Cooldown => ArenaResult::Cooldown,
        ArenaRefusal::Fugitive => ArenaResult::Fugitive,
        ArenaRefusal::InvitesOff => ArenaResult::InvitesOff,
        ArenaRefusal::UnknownInvite => ArenaResult::UnknownInvite,
        ArenaRefusal::Capacity => ArenaResult::Capacity,
        ArenaRefusal::InvalidSides => ArenaResult::InvalidSides,
    }
}

impl Owner {
    /// Handle one `IntentKind::Arena` from `character` holding `route`.
    pub(in crate::runtime) fn start_arena(
        &mut self,
        character: CharacterId,
        route: ControlLease,
        action: ArenaAction,
        now: Instant,
    ) -> ResultCode {
        let handle = route.entity();
        let request = match action {
            ArenaAction::Inspect => None,
            ArenaAction::Enter => Some(ArenaRequest::Enter),
            ArenaAction::Leave => Some(ArenaRequest::Leave),
            ArenaAction::Invite {
                character_id,
                group,
            } => {
                let Some(to) = CharacterId::new(character_id) else {
                    return ResultCode::InvalidIntent;
                };
                if group && self.party_roster(character, handle.region, 1).is_empty() {
                    return self.answer_arena(character, route, ArenaResult::NoParty, now);
                }
                let kind = if group {
                    BoutKind::Group
                } else {
                    BoutKind::Duel
                };
                Some(ArenaRequest::Invite { to, kind })
            }
            ArenaAction::Accept { invite } => {
                let rosters = self.group_rosters(character, handle.region, invite);
                Some(ArenaRequest::Accept { invite, rosters })
            }
            ArenaAction::Dismiss { invite } => Some(ArenaRequest::Dismiss { invite }),
            ArenaAction::SetInvites { accepting } => Some(ArenaRequest::SetInvites { accepting }),
        };
        let result = match request {
            None => ArenaResult::Ready,
            Some(request) => match self.world.arena_request(route, request) {
                Ok(_) => ArenaResult::Applied,
                Err(refusal) => result_of(refusal),
            },
        };
        self.answer_arena(character, route, result, now)
    }

    fn answer_arena(
        &mut self,
        character: CharacterId,
        route: ControlLease,
        result: ArenaResult,
        now: Instant,
    ) -> ResultCode {
        let Some(view) = self.arena_view(character, route.entity(), result) else {
            return ResultCode::RuleRejected;
        };
        if !self.send_arena(character, view, now) {
            return ResultCode::Busy;
        }
        match result {
            ArenaResult::Ready | ArenaResult::Applied => ResultCode::Accepted,
            _ => ResultCode::RuleRejected,
        }
    }

    /// `leader` first, then the online members of its party in `region`, at most `limit`.
    /// Empty when `leader` has no party.
    fn party_roster(
        &self,
        leader: CharacterId,
        region: RegionId,
        limit: usize,
    ) -> Vec<CharacterId> {
        let Some(party) = self.residents.get(&leader).and_then(|r| r.lawless.party_id) else {
            return Vec::new();
        };
        let mut roster = vec![leader];
        roster.extend(
            self.residents
                .iter()
                .filter(|(c, r)| {
                    **c != leader
                        && r.session.is_some()
                        && r.handle.region == region
                        && r.lawless.party_id == Some(party)
                })
                .map(|(&c, _)| c),
        );
        roster.truncate(limit.max(1));
        roster
    }

    /// The two sides of a group challenge `invite` addressed to `acceptor`, from the server's
    /// party records; `None` for a duel or an unknown challenge (the authority decides).
    fn group_rosters(
        &self,
        acceptor: CharacterId,
        region: RegionId,
        invite: u32,
    ) -> Option<[Vec<CharacterId>; 2]> {
        let state = self.world.region(region)?;
        let handle = self.residents.get(&acceptor)?.handle;
        let found = state
            .arena_status(handle)?
            .incoming
            .into_iter()
            .find(|i| i.id == invite && i.kind == BoutKind::Group)?;
        let limit = usize::from(state.definition().arena()?.tuning().max_group_side());
        let mut challenger = self.party_roster(found.from, region, limit);
        if challenger.is_empty() {
            challenger.push(found.from);
        }
        let mut defender = self.party_roster(acceptor, region, limit);
        if defender.is_empty() {
            defender.push(acceptor);
        }
        // Somebody in both parties fights for the challenger only.
        defender.retain(|c| *c == acceptor || !challenger.contains(c));
        Some([challenger, defender])
    }
}
