//! Social store façade: chat, mutes, friends, blocks, parties, guilds, and mail types (`C019`).

mod chat;
mod friends_parties;
mod guilds;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ids::{AccountId, CharacterId, GuildId, ItemInstanceId, MailId, PartyId, TimestampMs};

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
    Recruit,
}

impl GuildRole {
    pub fn can_invite(self) -> bool {
        matches!(self, Self::Leader | Self::Officer)
    }

    pub fn can_remove(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::Leader, Self::Officer | Self::Member | Self::Recruit)
                | (Self::Officer, Self::Member | Self::Recruit)
        )
    }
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

    /// Total `reward_token` currently held inside unclaimed/unrefunded mail attachments.
    pub fn total_unclaimed_mail_tokens(&self) -> i64 {
        self.mails
            .values()
            .filter(|m| m.claimed_at_ms.is_none() && m.refunded_at_ms.is_none())
            .map(|m| m.attached_tokens)
            .sum()
    }
}
