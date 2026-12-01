//! Authoritative `BackendEngine` façades for parties, guilds, and server-scored territory capture (`C019`, `BE017`, `BE25` F2).

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, GuildId, OperationId, PartyId, TimestampMs};
use crate::social::GuildRole;
use crate::transactions::{ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::char_actor;

/// Proposed rule (`docs/GAME-DESIGN.md`): server-awarded control points per validated territory contest step.
pub const TERRITORY_CONTEST_POINTS: u32 = 10;
/// Proposed rule (`docs/GAME-DESIGN.md`): minimum interval between contest contributions by one character.
pub const TERRITORY_CONTEST_COOLDOWN_MS: u64 = 5_000;

/// Outcome of a server-scored `TerritoryContest` action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerritoryContestResult {
    pub territory_id: String,
    pub guild_id: GuildId,
    pub points_awarded: u32,
    pub control_progress: u32,
    pub captured: bool,
}

impl BackendEngine {
    /// Creates a new party led by `leader_id`.
    pub fn party_create(&mut self, leader_id: CharacterId) -> BackendResult<PartyId> {
        self.ensure_db_available()?;
        if !self.characters.contains_key(&leader_id) {
            return Err(BackendError::NotFound(format!("character {leader_id}")));
        }
        self.social.create_party(leader_id)
    }

    /// Invites `invitee_id` into `party_id` (enforces leader ownership and block lists).
    pub fn party_invite(
        &mut self,
        party_id: PartyId,
        leader_id: CharacterId,
        invitee_id: CharacterId,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let leader = self
            .characters
            .get(&leader_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {leader_id}")))?;
        let invitee = self
            .characters
            .get(&invitee_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {invitee_id}")))?;
        if self
            .social
            .is_blocked(invitee.account_id, leader.account_id)
        {
            return Err(BackendError::PermissionDenied("blocked by invitee".into()));
        }
        self.social.invite_to_party(party_id, leader_id, invitee_id)
    }

    /// Accepts a pending party invitation for `invitee_id`.
    pub fn party_accept_invite(
        &mut self,
        party_id: PartyId,
        invitee_id: CharacterId,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        if !self.characters.contains_key(&invitee_id) {
            return Err(BackendError::NotFound(format!("character {invitee_id}")));
        }
        self.social.accept_party_invite(party_id, invitee_id)
    }

    /// Creates a new guild led by `leader_id` with an idempotent receipt.
    pub fn guild_create(
        &mut self,
        leader_id: CharacterId,
        name: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<GuildId> {
        self.ensure_db_available()?;
        if !self.characters.contains_key(&leader_id) {
            return Err(BackendError::NotFound(format!("character {leader_id}")));
        }
        let actor = char_actor(leader_id);
        let fp = fingerprint_payload("guild_create", &(leader_id, name))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let guild_id = self.social.create_guild(leader_id, name, now_ms)?;
        self.record_committed_receipt(operation_id, actor, "guild_create", fp, &guild_id, now_ms)?;
        Ok(guild_id)
    }

    /// Adds `target_id` to `guild_id` on behalf of a `Leader` or `Officer`.
    pub fn guild_add_member(
        &mut self,
        guild_id: GuildId,
        actor_id: CharacterId,
        target_id: CharacterId,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        if !self.characters.contains_key(&target_id) {
            return Err(BackendError::NotFound(format!("character {target_id}")));
        }
        self.social.add_guild_member(guild_id, actor_id, target_id)
    }

    /// Updates `target_id`'s guild role (leader-only; promoting to `Leader` transfers leadership).
    pub fn guild_set_role(
        &mut self,
        guild_id: GuildId,
        actor_id: CharacterId,
        target_id: CharacterId,
        role: GuildRole,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        self.social
            .set_guild_role(guild_id, actor_id, target_id, role)
    }

    /// Removes `target_id` from `guild_id` enforcing rank hierarchy.
    pub fn guild_kick_member(
        &mut self,
        guild_id: GuildId,
        actor_id: CharacterId,
        target_id: CharacterId,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        self.social.kick_guild_member(guild_id, actor_id, target_id)
    }

    /// Server-scored territory capture contribution (`BE017`, `BE24` §2.2).
    ///
    /// Clients never supply capture points: the server verifies guild membership,
    /// authoritative region presence, open contest window, and per-character cooldown,
    /// awarding `TERRITORY_CONTEST_POINTS` per validated step.
    pub fn territory_contest(
        &mut self,
        character_id: CharacterId,
        territory_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<TerritoryContestResult> {
        self.ensure_db_available()?;
        self.last_observed_ms = self.last_observed_ms.max(now_ms);
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?;
        let guild_id = self
            .social
            .character_guild
            .get(&character_id)
            .copied()
            .ok_or_else(|| {
                BackendError::PermissionDenied("must belong to a guild to contest territory".into())
            })?;
        let catalog = self.content.active().clone();
        let def = catalog
            .territories
            .get(territory_id)
            .ok_or_else(|| BackendError::NotFound(format!("territory {territory_id}")))?;
        if profile.region_id != def.region_id {
            return Err(BackendError::OutOfRange(format!(
                "character must be in region {} to contest {}",
                def.region_id, territory_id
            )));
        }
        if let Some(&ready_at) = self.territory_contest_cooldowns.get(&character_id)
            && now_ms < ready_at
        {
            return Err(BackendError::RateLimited(
                "territory contest on cooldown".into(),
            ));
        }
        let captured = self.territories.contribute_capture(
            &catalog,
            &self.social,
            territory_id,
            guild_id,
            TERRITORY_CONTEST_POINTS,
            now_ms,
        )?;
        self.territory_contest_cooldowns.insert(
            character_id,
            now_ms.saturating_add(TERRITORY_CONTEST_COOLDOWN_MS),
        );
        let control_progress = self
            .territories
            .territories
            .get(territory_id)
            .map_or(0, |t| t.control_progress);
        Ok(TerritoryContestResult {
            territory_id: territory_id.to_string(),
            guild_id,
            points_awarded: TERRITORY_CONTEST_POINTS,
            control_progress,
            captured,
        })
    }
}
