//! Quest reward claims, world event claims, and transactional domain event emission (`BE016`, `C020`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs};
use crate::quests::QuestProgress;
use crate::transactions::{DomainEvent, ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::char_actor;

impl BackendEngine {
    /// Accepts a catalog quest for `character_id`, enforcing level requirements (`BE015`, `BE25` F2).
    pub fn quest_accept(
        &mut self,
        character_id: CharacterId,
        quest_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<QuestProgress> {
        self.ensure_db_available()?;
        self.last_observed_ms = self.last_observed_ms.max(now_ms);
        let level = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?
            .level;
        let catalog = self.content.active().clone();
        self.quests
            .accept(&catalog, character_id, level, quest_id, now_ms)
            .cloned()
    }

    pub fn claim_quest_reward(
        &mut self,
        character_id: CharacterId,
        quest_id: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("quest_claim", &(character_id, quest_id))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let catalog = self.content.active().clone();
        let def = catalog
            .quests
            .get(quest_id)
            .ok_or_else(|| BackendError::NotFound(format!("quest {quest_id}")))?;
        let rewards: Vec<(String, u32)> = def
            .reward_items
            .iter()
            .map(|reward| (reward.item_id.clone(), reward.qty))
            .collect();
        self.rehearse_rewards(character_id, &catalog, &rewards)?;
        self.quests.mark_claimed(character_id, quest_id, now_ms)?;
        if def.reward_tokens > 0 {
            self.ledger.credit_from_mint(
                character_id,
                def.reward_tokens,
                operation_id,
                "quest_reward",
                now_ms,
            )?;
        }
        if let Some(profile) = self.characters.get_mut(&character_id) {
            profile.grant_xp(def.reward_xp, &catalog);
        }
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        for reward in &def.reward_items {
            inv.deliver_reward_item(
                &catalog,
                &mut self.items,
                &reward.item_id,
                reward.qty,
                operation_id,
                "quest_reward",
                now_ms,
            )?;
        }
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "quest_claim",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    pub fn claim_world_event_reward(
        &mut self,
        character_id: CharacterId,
        event_id: &str,
        occurrence_id: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "world_event_claim",
            &(character_id, event_id, occurrence_id),
        )?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let catalog = self.content.active().clone();
        let def = catalog
            .events
            .get(event_id)
            .ok_or_else(|| BackendError::NotFound(format!("world event {event_id}")))?;
        let rewards: Vec<(String, u32)> = def
            .reward_items
            .iter()
            .map(|reward| (reward.item_id.clone(), reward.qty))
            .collect();
        self.rehearse_rewards(character_id, &catalog, &rewards)?;
        self.world_events.validate_and_mark_claim(
            &catalog,
            event_id,
            occurrence_id,
            character_id,
            now_ms,
        )?;
        if def.reward_tokens > 0 {
            self.ledger.credit_from_mint(
                character_id,
                def.reward_tokens,
                operation_id,
                "world_event_reward",
                now_ms,
            )?;
        }
        if let Some(profile) = self.characters.get_mut(&character_id) {
            profile.grant_xp(def.reward_xp, &catalog);
        }
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        for reward in &def.reward_items {
            inv.deliver_reward_item(
                &catalog,
                &mut self.items,
                &reward.item_id,
                reward.qty,
                operation_id,
                "world_event_reward",
                now_ms,
            )?;
        }
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "world_event_claim",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    /// Emits a transactional outbox event AND synchronously feeds the quest tracker.
    pub fn emit_domain_event(
        &mut self,
        operation_id: OperationId,
        topic: &str,
        event: DomainEvent,
        now_ms: TimestampMs,
    ) {
        let catalog = self.content.active().clone();
        self.quests.apply_event(&catalog, &event, now_ms);
        self.outbox.enqueue(operation_id, topic, event, now_ms);
    }
}
