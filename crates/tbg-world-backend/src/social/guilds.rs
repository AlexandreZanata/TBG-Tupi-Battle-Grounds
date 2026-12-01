//! Persistent guild creation, membership, role hierarchy, and leadership transfer (`C019`).

use std::collections::BTreeMap;

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, GuildId, TimestampMs, Uuid128};

use super::{Guild, GuildRole, SocialStore};

impl SocialStore {
    pub fn create_guild(
        &mut self,
        leader: CharacterId,
        name: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<GuildId> {
        let trimmed = name.trim();
        if !(3..=32).contains(&trimmed.len()) {
            return Err(BackendError::InvalidInput(
                "guild name must be 3..=32 chars".into(),
            ));
        }
        let canonical = trimmed.to_ascii_lowercase();
        if self.guild_names.contains_key(&canonical) {
            return Err(BackendError::AlreadyExists(format!(
                "guild {trimmed} exists"
            )));
        }
        if self.character_guild.contains_key(&leader) {
            return Err(BackendError::InvalidState(
                "character already in a guild".into(),
            ));
        }
        let guild_id = Uuid128::random_v4()?;
        let mut members = BTreeMap::new();
        members.insert(leader, GuildRole::Leader);
        self.guilds.insert(
            guild_id,
            Guild {
                guild_id,
                name: trimmed.to_string(),
                leader_id: leader,
                members,
                created_at_ms: now_ms,
            },
        );
        self.guild_names.insert(canonical, guild_id);
        self.character_guild.insert(leader, guild_id);
        Ok(guild_id)
    }

    pub fn add_guild_member(
        &mut self,
        guild_id: GuildId,
        actor: CharacterId,
        target: CharacterId,
    ) -> BackendResult<()> {
        if self.character_guild.contains_key(&target) {
            return Err(BackendError::InvalidState(
                "target already in a guild".into(),
            ));
        }
        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| BackendError::NotFound("guild not found".into()))?;
        let role = guild
            .members
            .get(&actor)
            .copied()
            .ok_or_else(|| BackendError::PermissionDenied("actor not in guild".into()))?;
        if !matches!(role, GuildRole::Leader | GuildRole::Officer) {
            return Err(BackendError::PermissionDenied(
                "requires Leader or Officer".into(),
            ));
        }
        guild.members.insert(target, GuildRole::Member);
        self.character_guild.insert(target, guild_id);
        Ok(())
    }

    pub fn set_guild_role(
        &mut self,
        guild_id: GuildId,
        actor: CharacterId,
        target: CharacterId,
        new_role: GuildRole,
    ) -> BackendResult<()> {
        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| BackendError::NotFound("guild not found".into()))?;
        if guild.leader_id != actor {
            return Err(BackendError::PermissionDenied(
                "only guild leader may assign roles".into(),
            ));
        }
        if !guild.members.contains_key(&target) {
            return Err(BackendError::NotFound("target not in guild".into()));
        }
        if new_role == GuildRole::Leader {
            guild.members.insert(actor, GuildRole::Officer);
            guild.members.insert(target, GuildRole::Leader);
            guild.leader_id = target;
        } else {
            if target == actor {
                return Err(BackendError::InvalidState(
                    "leader cannot demote self directly".into(),
                ));
            }
            guild.members.insert(target, new_role);
        }
        Ok(())
    }

    pub fn kick_guild_member(
        &mut self,
        guild_id: GuildId,
        actor: CharacterId,
        target: CharacterId,
    ) -> BackendResult<()> {
        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| BackendError::NotFound("guild not found".into()))?;
        let actor_role = guild
            .members
            .get(&actor)
            .copied()
            .ok_or_else(|| BackendError::PermissionDenied("not in guild".into()))?;
        let target_role = guild
            .members
            .get(&target)
            .copied()
            .ok_or_else(|| BackendError::NotFound("target not in guild".into()))?;
        let allowed = matches!(
            (actor_role, target_role),
            (GuildRole::Leader, GuildRole::Officer | GuildRole::Member)
                | (GuildRole::Officer, GuildRole::Member)
        );
        if !allowed {
            return Err(BackendError::PermissionDenied(
                "insufficient guild rank to kick".into(),
            ));
        }
        guild.members.remove(&target);
        self.character_guild.remove(&target);
        Ok(())
    }
}
