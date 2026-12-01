//! Social foundation: rate-limited chat, friends, blocks, parties, guilds, and escrow-backed mail (`BE016`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{
    AccountId, CharacterId, GuildId, ItemInstanceId, MailId, PartyId, TimestampMs, Uuid128,
};

pub const MAX_CHAT_BYTES: usize = 280;
pub const MAX_MAIL_SUBJECT_BYTES: usize = 80;
pub const MAX_MAIL_BODY_BYTES: usize = 1_024;
/// Unsettled mail a character can hold; more is refused, not dropped.
pub const MAX_INBOX_MAILS: usize = 100;
/// The longest a mail may wait before its attachments return to the sender.
pub const MAX_MAIL_TTL_MS: u64 = 30 * 24 * 60 * 60 * 1_000;
pub const MAX_PARTY_SIZE: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatChannel {
    Local,
    Global,
    Whisper { target_account_id: AccountId },
    Guild(GuildId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub sender_account_id: AccountId,
    pub sender_character_id: CharacterId,
    pub channel: ChatChannel,
    pub text: String,
    pub sent_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FriendStatus {
    Pending,
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuildRole {
    Leader,
    Officer,
    Member,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guild {
    pub guild_id: GuildId,
    pub name: String,
    pub leader_id: CharacterId,
    pub members: BTreeMap<CharacterId, GuildRole>,
    pub created_at_ms: TimestampMs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Party {
    pub party_id: PartyId,
    pub leader_id: CharacterId,
    pub members: BTreeSet<CharacterId>,
    pub pending_invites: BTreeSet<CharacterId>,
}

/// Persistent mail with optional escrow-backed `reward_token` and item attachment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailMessage {
    pub mail_id: MailId,
    pub sender_id: CharacterId,
    pub recipient_id: CharacterId,
    pub subject: String,
    pub body: String,
    pub attached_tokens: i64,
    pub attached_item_id: Option<String>,
    pub attached_qty: u32,
    pub attached_instance_id: Option<ItemInstanceId>,
    pub claimed_at_ms: Option<TimestampMs>,
    pub refunded_at_ms: Option<TimestampMs>,
    pub created_at_ms: TimestampMs,
    pub expires_at_ms: TimestampMs,
}

/// Authoritative social store (chat, mutes, blocks, friends, parties, guilds, persistent mail).
#[derive(Debug, Default, Clone)]
pub struct SocialStore {
    /// Muted accounts -> expiry timestamp.
    pub muted_until: BTreeMap<AccountId, TimestampMs>,
    /// Chat rate window per account: `(window_start_ms, count)`.
    chat_rate: BTreeMap<AccountId, (TimestampMs, u32)>,
    pub chat_log: Vec<ChatMessage>,
    /// Canonical pair `(min(a,b), max(a,b))` -> `(status, requester)`.
    pub friends: BTreeMap<(AccountId, AccountId), (FriendStatus, AccountId)>,
    /// `blocker -> blocked set`.
    pub blocks: BTreeMap<AccountId, BTreeSet<AccountId>>,
    pub parties: BTreeMap<PartyId, Party>,
    pub character_party: BTreeMap<CharacterId, PartyId>,
    pub guilds: BTreeMap<GuildId, Guild>,
    pub guild_names: BTreeMap<String, GuildId>,
    pub character_guild: BTreeMap<CharacterId, GuildId>,
    pub mails: BTreeMap<MailId, MailMessage>,
}

impl SocialStore {
    pub const CHAT_WINDOW_MS: u64 = 10_000;
    pub const MAX_CHAT_PER_WINDOW: u32 = 5;

    /// Only the audited `BackendEngine::admin_mute_account` mutes (BE014).
    pub(crate) fn mute_account(&mut self, account_id: AccountId, until_ms: TimestampMs) {
        self.muted_until.insert(account_id, until_ms);
    }

    pub fn is_blocked(&self, recipient_account: AccountId, sender_account: AccountId) -> bool {
        self.blocks
            .get(&recipient_account)
            .is_some_and(|set| set.contains(&sender_account))
    }

    /// Sends a bounded, rate-limited, mute-checked chat message.
    pub fn send_chat(
        &mut self,
        sender_account_id: AccountId,
        sender_character_id: CharacterId,
        channel: ChatChannel,
        text: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<ChatMessage> {
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_CHAT_BYTES {
            return Err(BackendError::InvalidInput(format!(
                "chat text must be 1..={MAX_CHAT_BYTES} bytes"
            )));
        }
        if let Some(&until) = self.muted_until.get(&sender_account_id) {
            if now_ms < until {
                return Err(BackendError::PermissionDenied("account is muted".into()));
            }
        }
        let rate = self
            .chat_rate
            .entry(sender_account_id)
            .or_insert((now_ms, 0));
        if now_ms.saturating_sub(rate.0) >= Self::CHAT_WINDOW_MS {
            *rate = (now_ms, 1);
        } else if rate.1 >= Self::MAX_CHAT_PER_WINDOW {
            return Err(BackendError::RateLimited("chat rate limit exceeded".into()));
        } else {
            rate.1 += 1;
        }
        if let ChatChannel::Whisper { target_account_id } = channel {
            if self.is_blocked(target_account_id, sender_account_id) {
                return Err(BackendError::PermissionDenied(
                    "blocked by recipient".into(),
                ));
            }
        }
        // Only members speak in a guild channel.
        if let ChatChannel::Guild(guild_id) = channel
            && self.character_guild.get(&sender_character_id) != Some(&guild_id)
        {
            return Err(BackendError::PermissionDenied(
                "not a member of this guild".into(),
            ));
        }
        let msg = ChatMessage {
            sender_account_id,
            sender_character_id,
            channel,
            text: trimmed.to_string(),
            sent_at_ms: now_ms,
        };
        if self.chat_log.len() >= 2_000 {
            self.chat_log.remove(0);
        }
        self.chat_log.push(msg.clone());
        Ok(msg)
    }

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
        let allowed = match (actor_role, target_role) {
            (GuildRole::Leader, GuildRole::Officer | GuildRole::Member) => true,
            (GuildRole::Officer, GuildRole::Member) => true,
            _ => false,
        };
        if !allowed {
            return Err(BackendError::PermissionDenied(
                "insufficient guild rank to kick".into(),
            ));
        }
        guild.members.remove(&target);
        self.character_guild.remove(&target);
        Ok(())
    }

    /// Total `reward_token` currently held inside unclaimed/unrefunded mail attachments.
    pub fn total_unclaimed_mail_tokens(&self) -> i64 {
        self.mails
            .values()
            .filter(|m| m.claimed_at_ms.is_none() && m.refunded_at_ms.is_none())
            .map(|m| m.attached_tokens)
            .sum()
    }
}

const fn canonical_acc_pair(a: AccountId, b: AccountId) -> (AccountId, AccountId) {
    if a < b { (a, b) } else { (b, a) }
}
