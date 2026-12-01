//! Account mutes, block checks, rate-limited chat channels, and message logging (`C019`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, TimestampMs};

use super::{ChatChannel, ChatMessage, MAX_CHAT_BYTES, SocialStore};

impl SocialStore {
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
        if let Some(&until) = self.muted_until.get(&sender_account_id)
            && now_ms < until
        {
            return Err(BackendError::PermissionDenied("account is muted".into()));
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
        if let ChatChannel::Whisper { target_account_id } = channel
            && self.is_blocked(target_account_id, sender_account_id)
        {
            return Err(BackendError::PermissionDenied(
                "blocked by recipient".into(),
            ));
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
}
