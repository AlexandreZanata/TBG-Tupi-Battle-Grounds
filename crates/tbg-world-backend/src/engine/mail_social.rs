//! Persistent escrow-backed player mail and account-owned character chat (`BE010`, `C019`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{
    AccountId, CharacterId, ItemInstanceId, MailId, OperationId, TimestampMs, Uuid128,
};
use crate::items::ItemLocation;
use crate::social::{
    ChatChannel, ChatMessage, MAX_INBOX_MAILS, MAX_MAIL_BODY_BYTES, MAX_MAIL_SUBJECT_BYTES,
    MAX_MAIL_TTL_MS, MailMessage,
};
use crate::transactions::{ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::{MAIL_REFUND_ACTOR, char_actor};

impl BackendEngine {
    pub fn send_mail(
        &mut self,
        sender_id: CharacterId,
        recipient_id: CharacterId,
        subject: &str,
        body: &str,
        attached_tokens: i64,
        attached_instance_id: Option<ItemInstanceId>,
        ttl_ms: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<MailId> {
        self.ensure_db_available()?;
        if sender_id == recipient_id
            || subject.len() > MAX_MAIL_SUBJECT_BYTES
            || body.len() > MAX_MAIL_BODY_BYTES
            || attached_tokens < 0
            || ttl_ms == 0
        {
            return Err(BackendError::InvalidInput("invalid mail parameters".into()));
        }
        if ttl_ms > MAX_MAIL_TTL_MS {
            return Err(BackendError::InvalidInput("mail lifetime too long".into()));
        }
        // The whole request is fingerprinted and replayed before any check
        // that could change between attempts (a later block, a full inbox).
        let actor = char_actor(sender_id);
        let fp = fingerprint_payload(
            "send_mail",
            &(
                sender_id,
                recipient_id,
                subject,
                body,
                attached_tokens,
                attached_instance_id,
                ttl_ms,
            ),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let account_of = |id: CharacterId| {
            self.characters
                .get(&id)
                .map(|profile| profile.account_id)
                .ok_or_else(|| BackendError::NotFound(format!("character {id}")))
        };
        let sender_acc = account_of(sender_id)?;
        let recipient_acc = account_of(recipient_id)?;
        if self.social.is_blocked(recipient_acc, sender_acc) {
            return Err(BackendError::PermissionDenied(
                "blocked by recipient".into(),
            ));
        }
        let unsettled = self
            .social
            .mails
            .values()
            .filter(|mail| {
                mail.recipient_id == recipient_id
                    && mail.claimed_at_ms.is_none()
                    && mail.refunded_at_ms.is_none()
            })
            .count();
        if unsettled >= MAX_INBOX_MAILS {
            return Err(BackendError::InvalidState("recipient inbox is full".into()));
        }
        // Everything that could fail is checked before tokens or the item move.
        if let Some(inst_id) = attached_instance_id {
            let held = self
                .inventories
                .get(&sender_id)
                .ok_or_else(|| BackendError::NotFound("inventory".into()))?
                .slots
                .values()
                .any(|slot| slot.instance_id == Some(inst_id) && slot.reserved_qty == 0);
            if !held {
                return Err(BackendError::ItemUnavailable(
                    "attachment is not a free item in the sender's inventory".into(),
                ));
            }
            if self.items.get(inst_id).is_some_and(|inst| inst.bound) {
                return Err(BackendError::ItemUnavailable(
                    "bound item cannot be mailed".into(),
                ));
            }
        }
        if attached_tokens > self.ledger.balance(sender_id).available {
            return Err(BackendError::InsufficientFunds {
                required: attached_tokens,
                available: self.ledger.balance(sender_id).available,
            });
        }

        let mail_id = Uuid128::random_v4()?;
        let mut attached_item_id = None;
        let mut attached_qty = 0;
        if let Some(inst_id) = attached_instance_id {
            let slot = self
                .inventories
                .get_mut(&sender_id)
                .ok_or_else(|| BackendError::NotFound("inventory".into()))?
                .remove_instance(inst_id)?;
            self.items.move_instance(
                inst_id,
                Some(sender_id),
                ItemLocation::MailEscrow { mail_id, sender_id },
            )?;
            attached_item_id = Some(slot.item_id);
            attached_qty = 1;
        }
        if attached_tokens > 0 {
            self.ledger.deposit_to_escrow_pool(
                sender_id,
                attached_tokens,
                operation_id,
                "mail_escrow_deposit",
                now_ms,
            )?;
        }

        self.social.mails.insert(
            mail_id,
            MailMessage {
                mail_id,
                sender_id,
                recipient_id,
                subject: subject.to_string(),
                body: body.to_string(),
                attached_tokens,
                attached_item_id,
                attached_qty,
                attached_instance_id,
                claimed_at_ms: None,
                refunded_at_ms: None,
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(ttl_ms),
            },
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{sender_id}"),
            "send_mail",
            fp,
            &mail_id,
            now_ms,
        )?;
        Ok(mail_id)
    }

    pub fn claim_mail_attachments(
        &mut self,
        recipient_id: CharacterId,
        mail_id: MailId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(recipient_id);
        let fp = fingerprint_payload("claim_mail", &(recipient_id, mail_id))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let mail = self
            .social
            .mails
            .get(&mail_id)
            .ok_or_else(|| BackendError::NotFound("mail not found".into()))?
            .clone();
        if mail.recipient_id != recipient_id {
            return Err(BackendError::PermissionDenied("not mail recipient".into()));
        }
        if mail.claimed_at_ms.is_some() || mail.refunded_at_ms.is_some() {
            return Err(BackendError::InvalidState(
                "mail attachments already settled".into(),
            ));
        }
        if now_ms >= mail.expires_at_ms {
            return Err(BackendError::Expired("mail expired".into()));
        }
        if let Some(inst_id) = mail.attached_instance_id {
            self.inventories
                .get_mut(&recipient_id)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        }
        if mail.attached_tokens > 0 {
            self.ledger.release_from_escrow_pool(
                recipient_id,
                mail.attached_tokens,
                operation_id,
                "mail_claim_tokens",
                now_ms,
            )?;
        }
        self.social.mails.get_mut(&mail_id).unwrap().claimed_at_ms = Some(now_ms);
        self.record_committed_receipt(
            operation_id,
            format!("char:{recipient_id}"),
            "claim_mail",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    /// Mail past its expiry whose attachments were never claimed: what a
    /// sweeper passes to `refund_expired_mail`.
    pub fn expired_unsettled_mail(&self, now_ms: TimestampMs) -> Vec<MailId> {
        self.social
            .mails
            .values()
            .filter(|mail| {
                now_ms >= mail.expires_at_ms
                    && mail.claimed_at_ms.is_none()
                    && mail.refunded_at_ms.is_none()
                    && (mail.attached_tokens > 0 || mail.attached_instance_id.is_some())
            })
            .map(|mail| mail.mail_id)
            .collect()
    }

    /// Return an expired mail's escrowed tokens and item to its sender (the
    /// item goes to the pending box when the inventory is full). Idempotent.
    pub fn refund_expired_mail(
        &mut self,
        mail_id: MailId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let fp = fingerprint_payload("refund_mail", &mail_id)?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(MAIL_REFUND_ACTOR, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let mail = self
            .social
            .mails
            .get(&mail_id)
            .ok_or_else(|| BackendError::NotFound("mail not found".into()))?
            .clone();
        if mail.claimed_at_ms.is_some() || mail.refunded_at_ms.is_some() {
            return Err(BackendError::InvalidState(
                "mail attachments already settled".into(),
            ));
        }
        if now_ms < mail.expires_at_ms {
            return Err(BackendError::InvalidState("mail has not expired".into()));
        }
        let inventory = self
            .inventories
            .get(&mail.sender_id)
            .ok_or_else(|| BackendError::NotFound("sender inventory".into()))?;
        if mail.attached_instance_id.is_some() && inventory.instance_room() == 0 {
            return Err(BackendError::PendingRewardsFull);
        }
        if let Some(inst_id) = mail.attached_instance_id {
            self.inventories
                .get_mut(&mail.sender_id)
                .ok_or_else(|| BackendError::NotFound("sender inventory".into()))?
                .return_instance(&mut self.items, inst_id, operation_id, now_ms)?;
        }
        if mail.attached_tokens > 0 {
            self.ledger.release_from_escrow_pool(
                mail.sender_id,
                mail.attached_tokens,
                operation_id,
                "mail_refund_tokens",
                now_ms,
            )?;
        }
        if let Some(mail) = self.social.mails.get_mut(&mail_id) {
            mail.refunded_at_ms = Some(now_ms);
        }
        self.record_committed_receipt(
            operation_id,
            MAIL_REFUND_ACTOR.to_string(),
            "refund_mail",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    /// Chat as an owned character: the account must own the speaker.
    pub fn send_chat(
        &mut self,
        account_id: AccountId,
        character_id: CharacterId,
        channel: ChatChannel,
        text: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<ChatMessage> {
        let owned = self
            .characters
            .get(&character_id)
            .is_some_and(|profile| profile.account_id == account_id);
        if !owned {
            return Err(BackendError::PermissionDenied(
                "character does not belong to the account".into(),
            ));
        }
        self.social
            .send_chat(account_id, character_id, channel, text, now_ms)
    }
}
