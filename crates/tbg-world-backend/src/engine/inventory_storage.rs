//! Authoritative `BackendEngine` façades for inventory slots, personal storage, and pending rewards (`BE003`, `BE005`, `BE25` F2).

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, OperationId, TimestampMs, Uuid128};
use crate::transactions::{ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::char_actor;

impl BackendEngine {
    /// Moves or swaps two inventory slots belonging to `character_id`.
    pub fn inventory_move(
        &mut self,
        character_id: CharacterId,
        from_slot: usize,
        to_slot: usize,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        inv.move_slot(&mut self.items, from_slot, to_slot)
    }

    /// Splits `amount` unreserved stackable units from `from_slot` into empty `to_slot`.
    pub fn inventory_split(
        &mut self,
        character_id: CharacterId,
        from_slot: usize,
        to_slot: usize,
        amount: u32,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        inv.split_stack(from_slot, to_slot, amount)
    }

    /// Merges two unreserved stack slots of the same item respecting `max_stack`.
    pub fn inventory_merge(
        &mut self,
        character_id: CharacterId,
        from_slot: usize,
        to_slot: usize,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let catalog = self.content.active().clone();
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        inv.merge_slots(&catalog, from_slot, to_slot)
    }

    /// Permanently destroys an unreserved inventory slot, recording an idempotent receipt.
    pub fn inventory_destroy(
        &mut self,
        character_id: CharacterId,
        slot: usize,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("inventory_destroy", &(character_id, slot))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        inv.destroy_slot(&mut self.items, slot, operation_id, now_ms)?;
        self.record_committed_receipt(operation_id, actor, "inventory_destroy", fp, &true, now_ms)?;
        Ok(())
    }

    /// Deposits a stackable item quantity from inventory into personal storage (idempotent).
    pub fn storage_deposit_stack(
        &mut self,
        character_id: CharacterId,
        item_id: &str,
        qty: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("storage_deposit_stack", &(character_id, item_id, qty))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let catalog = self.content.active().clone();
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        let storage = self
            .storages
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("storage".into()))?;
        storage.deposit_stack(&catalog, inv, item_id, qty)?;
        self.record_committed_receipt(
            operation_id,
            actor,
            "storage_deposit_stack",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    /// Withdraws a stackable item quantity from personal storage into inventory (idempotent).
    pub fn storage_withdraw_stack(
        &mut self,
        character_id: CharacterId,
        item_id: &str,
        qty: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("storage_withdraw_stack", &(character_id, item_id, qty))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let catalog = self.content.active().clone();
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        let storage = self
            .storages
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("storage".into()))?;
        storage.withdraw_stack(&catalog, inv, item_id, qty)?;
        self.record_committed_receipt(
            operation_id,
            actor,
            "storage_withdraw_stack",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    /// Deposits a unique item instance from inventory into personal storage (idempotent).
    pub fn storage_deposit_instance(
        &mut self,
        character_id: CharacterId,
        instance_id: ItemInstanceId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<usize> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("storage_deposit_instance", &(character_id, instance_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        let storage = self
            .storages
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("storage".into()))?;
        let slot = storage.deposit_instance(&mut self.items, inv, instance_id)?;
        self.record_committed_receipt(
            operation_id,
            actor,
            "storage_deposit_instance",
            fp,
            &slot,
            now_ms,
        )?;
        Ok(slot)
    }

    /// Withdraws a unique item instance from personal storage into inventory (idempotent).
    pub fn storage_withdraw_instance(
        &mut self,
        character_id: CharacterId,
        instance_id: ItemInstanceId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<usize> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("storage_withdraw_instance", &(character_id, instance_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        let storage = self
            .storages
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("storage".into()))?;
        let slot = storage.withdraw_instance(&mut self.items, inv, instance_id)?;
        self.record_committed_receipt(
            operation_id,
            actor,
            "storage_withdraw_instance",
            fp,
            &slot,
            now_ms,
        )?;
        Ok(slot)
    }

    /// Moves a pending reward item from the character's bounded pending box into freed inventory (idempotent).
    pub fn claim_pending_reward(
        &mut self,
        character_id: CharacterId,
        reward_id: Uuid128,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("claim_pending_reward", &(character_id, reward_id))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let catalog = self.content.active().clone();
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        inv.claim_pending_reward(&catalog, &mut self.items, reward_id)?;
        self.record_committed_receipt(
            operation_id,
            actor,
            "claim_pending_reward",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }
}
