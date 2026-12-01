//! Account blocks, symmetric friendships, and bounded player party management (`C019`).

use std::collections::BTreeSet;

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, PartyId, Uuid128};

use super::{FriendStatus, MAX_PARTY_SIZE, Party, SocialStore};

impl SocialStore {
    pub fn block_account(&mut self, blocker: AccountId, blocked: AccountId) -> BackendResult<()> {
        if blocker == blocked {
            return Err(BackendError::SelfActionForbidden(
                "cannot block self".into(),
            ));
        }
        self.blocks.entry(blocker).or_default().insert(blocked);
        let pair = canonical_acc_pair(blocker, blocked);
        self.friends.remove(&pair);
        Ok(())
    }

    pub fn request_friend(&mut self, from: AccountId, to: AccountId) -> BackendResult<()> {
        if from == to {
            return Err(BackendError::SelfActionForbidden(
                "cannot friend self".into(),
            ));
        }
        if self.is_blocked(to, from) || self.is_blocked(from, to) {
            return Err(BackendError::PermissionDenied("account blocked".into()));
        }
        let pair = canonical_acc_pair(from, to);
        self.friends.insert(pair, (FriendStatus::Pending, from));
        Ok(())
    }

    pub fn accept_friend(
        &mut self,
        acceptor: AccountId,
        requester: AccountId,
    ) -> BackendResult<()> {
        let pair = canonical_acc_pair(acceptor, requester);
        let entry = self
            .friends
            .get_mut(&pair)
            .ok_or_else(|| BackendError::NotFound("friend request not found".into()))?;
        if entry.1 == acceptor {
            return Err(BackendError::PermissionDenied(
                "cannot accept own friend request".into(),
            ));
        }
        entry.0 = FriendStatus::Accepted;
        Ok(())
    }

    pub fn create_party(&mut self, leader: CharacterId) -> BackendResult<PartyId> {
        if self.character_party.contains_key(&leader) {
            return Err(BackendError::InvalidState("already in a party".into()));
        }
        let party_id = Uuid128::random_v4()?;
        let mut members = BTreeSet::new();
        members.insert(leader);
        self.parties.insert(
            party_id,
            Party {
                party_id,
                leader_id: leader,
                members,
                pending_invites: BTreeSet::new(),
            },
        );
        self.character_party.insert(leader, party_id);
        Ok(party_id)
    }

    pub fn invite_to_party(
        &mut self,
        party_id: PartyId,
        leader: CharacterId,
        invitee: CharacterId,
    ) -> BackendResult<()> {
        if self.character_party.contains_key(&invitee) {
            return Err(BackendError::InvalidState(
                "invitee already in a party".into(),
            ));
        }
        let party = self
            .parties
            .get_mut(&party_id)
            .ok_or_else(|| BackendError::NotFound("party not found".into()))?;
        if party.leader_id != leader {
            return Err(BackendError::PermissionDenied(
                "only party leader may invite".into(),
            ));
        }
        if party.members.len() >= MAX_PARTY_SIZE {
            return Err(BackendError::InvalidState("party is full".into()));
        }
        party.pending_invites.insert(invitee);
        Ok(())
    }

    pub fn accept_party_invite(
        &mut self,
        party_id: PartyId,
        invitee: CharacterId,
    ) -> BackendResult<()> {
        if self.character_party.contains_key(&invitee) {
            return Err(BackendError::InvalidState("already in a party".into()));
        }
        let party = self
            .parties
            .get_mut(&party_id)
            .ok_or_else(|| BackendError::NotFound("party not found".into()))?;
        if !party.pending_invites.remove(&invitee) {
            return Err(BackendError::PermissionDenied(
                "no pending party invite".into(),
            ));
        }
        if party.members.len() >= MAX_PARTY_SIZE {
            return Err(BackendError::InvalidState("party is full".into()));
        }
        party.members.insert(invitee);
        self.character_party.insert(invitee, party_id);
        Ok(())
    }
}

const fn canonical_acc_pair(a: AccountId, b: AccountId) -> (AccountId, AccountId) {
    if a < b { (a, b) } else { (b, a) }
}
