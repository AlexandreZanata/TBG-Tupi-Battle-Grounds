//! Audited administrative moderation, currency grants, and live content publication (`BE014`, `BE015`).

use std::collections::BTreeSet;

use crate::accounts::AccountRole;
use crate::admin::AdminAuditLogEntry;
use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, OperationId, TimestampMs};
use crate::items::ItemLocation;
use crate::marketplace::ListingStatus;
use crate::transactions::{OperationReceipt, ReceiptCheck, fingerprint_payload};

use super::BackendEngine;

impl BackendEngine {
    pub fn admin_set_account_suspension(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        account_id: AccountId,
        suspended: bool,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<AdminAuditLogEntry> {
        self.ensure_db_available()?;
        ensure_admin_role_and_reason(actor_role, reason)?;
        // Replaying the same request returns its audit entry instead of
        // bumping the session generation and logging it twice.
        let fp = fingerprint_payload(
            "admin_suspension",
            &(actor_id, account_id, suspended, reason),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let before = self
            .accounts
            .get_account(account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?
            .status;
        self.accounts
            .set_suspension(account_id, suspended, Some(reason.to_string()), now_ms)?;
        let after = self
            .accounts
            .get_account(account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?
            .status;
        let entry = self.append_audit(
            actor_id,
            actor_role,
            if suspended {
                "suspend_account"
            } else {
                "unsuspend_account"
            },
            format!("account:{account_id}"),
            reason,
            operation_id,
            format!("{{\"status\":\"{before:?}\"}}"),
            format!("{{\"status\":\"{after:?}\"}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_suspension",
            fp,
            &entry,
            now_ms,
        )?;
        Ok(entry)
    }

    /// Audited, idempotent mute (BE014): Moderator or Admin with a reason.
    #[allow(clippy::too_many_arguments)]
    pub fn admin_mute_account(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        account_id: AccountId,
        until_ms: TimestampMs,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<AdminAuditLogEntry> {
        self.ensure_db_available()?;
        ensure_admin_role_and_reason(actor_role, reason)?;
        let fp = fingerprint_payload("admin_mute", &(actor_id, account_id, until_ms, reason))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        if self.accounts.get_account(account_id).is_none() {
            return Err(BackendError::NotFound(format!("account {account_id}")));
        }
        self.social.mute_account(account_id, until_ms);
        let entry = self.append_audit(
            actor_id,
            actor_role,
            "mute_account",
            format!("account:{account_id}"),
            reason,
            operation_id,
            "{}".into(),
            format!("{{\"muted_until_ms\":{until_ms}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_mute",
            fp,
            &entry,
            now_ms,
        )?;
        Ok(entry)
    }

    pub fn admin_grant_tokens(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        character_id: CharacterId,
        amount: i64,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<OperationReceipt> {
        self.ensure_db_available()?;
        ensure_admin_role_and_reason(actor_role, reason)?;
        if actor_role != AccountRole::Admin {
            return Err(BackendError::PermissionDenied(
                "only Admin may grant currency".into(),
            ));
        }
        let fp = fingerprint_payload(
            "admin_grant_tokens",
            &(actor_id, character_id, amount, reason),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return Ok(r);
        }
        if !self.characters.contains_key(&character_id) {
            return Err(BackendError::NotFound(format!("character {character_id}")));
        }
        let before = self.ledger.balance(character_id).available;
        self.ledger
            .credit_from_mint(character_id, amount, operation_id, "admin_grant", now_ms)?;
        let after = self.ledger.balance(character_id).available;
        self.append_audit(
            actor_id,
            actor_role,
            "grant_tokens",
            format!("character:{character_id}"),
            reason,
            operation_id,
            format!("{{\"available\":{before}}}"),
            format!("{{\"available\":{after}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_string(),
            "admin_grant_tokens",
            fp,
            &after,
            now_ms,
        )
    }

    /// Collects every `item_id` currently held in inventories, equipment, storage, pending rewards, market, or mail.
    pub fn referenced_item_ids(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for inv in self.inventories.values() {
            for slot in inv.slots.values() {
                ids.insert(slot.item_id.clone());
            }
            for pr in &inv.pending_rewards {
                ids.insert(pr.item_id.clone());
            }
        }
        for st in self.storages.values() {
            for slot in st.slots.values() {
                ids.insert(slot.item_id.clone());
            }
        }
        for inst in self.items.all_instances() {
            if inst.location != ItemLocation::Destroyed {
                ids.insert(inst.item_id.clone());
            }
        }
        // Expired listings still hold goods until reclaimed: keep their items.
        for l in self.marketplace.listings.values() {
            if matches!(l.status, ListingStatus::Active | ListingStatus::Expired) {
                ids.insert(l.item_id.clone());
            }
        }
        ids
    }

    /// Stages, validates, activates, and audits a live content revision (`BE021`).
    pub fn admin_publish_content(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        candidate: BackendCatalog,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u32> {
        self.ensure_db_available()?;
        ensure_content_admin(actor_role, reason)?;
        // The server's own digest of the candidate, not the one it claims.
        let digest = crate::live_content::catalog_content_digest(&candidate)?;
        let fp = fingerprint_payload("admin_publish_content", &(actor_id, digest, reason))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let prev_rev = self.content.active_revision();
        let referenced = self.referenced_item_ids();
        let rev = self
            .content
            .stage_candidate(candidate, &referenced, actor_id)?;
        let active = self.content.activate_staged(rev, actor_id, now_ms)?.clone();
        self.npc_shops.sync_with_catalog(&active);
        self.territories.sync_with_catalog(&active, now_ms);
        self.metrics.content_active_revision = rev;
        self.append_audit(
            actor_id,
            actor_role,
            "publish_content",
            format!("content_revision:{rev}"),
            reason,
            operation_id,
            format!("{{\"revision\":{prev_rev}}}"),
            format!("{{\"revision\":{rev}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_publish_content",
            fp,
            &rev,
            now_ms,
        )?;
        Ok(rev)
    }

    pub fn admin_rollback_content(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        target_revision: u32,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u32> {
        self.ensure_db_available()?;
        ensure_content_admin(actor_role, reason)?;
        let fp = fingerprint_payload(
            "admin_rollback_content",
            &(actor_id, target_revision, reason),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let prev_rev = self.content.active_revision();
        let referenced = self.referenced_item_ids();
        let active = self
            .content
            .rollback_to_revision(target_revision, &referenced, actor_id, now_ms)?
            .clone();
        self.npc_shops.sync_with_catalog(&active);
        self.territories.sync_with_catalog(&active, now_ms);
        self.metrics.content_active_revision = target_revision;
        self.append_audit(
            actor_id,
            actor_role,
            "rollback_content",
            format!("content_revision:{target_revision}"),
            reason,
            operation_id,
            format!("{{\"revision\":{prev_rev}}}"),
            format!("{{\"revision\":{target_revision}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_rollback_content",
            fp,
            &target_revision,
            now_ms,
        )?;
        Ok(target_revision)
    }

    pub fn admin_audit_logs(&self) -> &[AdminAuditLogEntry] {
        &self.admin_audit
    }
}

fn ensure_admin_role_and_reason(role: AccountRole, reason: &str) -> BackendResult<()> {
    if !matches!(role, AccountRole::Moderator | AccountRole::Admin) {
        return Err(BackendError::PermissionDenied(
            "requires Moderator or Admin role".into(),
        ));
    }
    let reason = reason.trim();
    if reason.len() < 3 || reason.len() > MAX_ADMIN_REASON_BYTES {
        return Err(BackendError::InvalidInput(
            "administrative action requires a reason of 3..=500 bytes".into(),
        ));
    }
    Ok(())
}

/// BE014-I03: live content changes are Admin-only, never Moderator.
fn ensure_content_admin(role: AccountRole, reason: &str) -> BackendResult<()> {
    ensure_admin_role_and_reason(role, reason)?;
    if role != AccountRole::Admin {
        return Err(BackendError::PermissionDenied(
            "only Admin may publish or roll back content".into(),
        ));
    }
    Ok(())
}

const MAX_ADMIN_REASON_BYTES: usize = 500;
