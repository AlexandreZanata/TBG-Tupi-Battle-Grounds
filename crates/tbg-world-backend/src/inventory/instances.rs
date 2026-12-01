//! Unique item instance placement, return, and bounded pending-reward delivery (`BE002`, `BE003`).

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{ItemInstanceId, OperationId, TimestampMs, Uuid128};
use crate::items::{ItemLocation, ItemStore};

use super::{CharacterInventory, InventorySlot, PendingRewardEntry};

impl CharacterInventory {
    /// Places an existing unique item instance into a free inventory slot and updates its location.
    pub fn add_instance(
        &mut self,
        items: &mut ItemStore,
        instance_id: ItemInstanceId,
    ) -> BackendResult<usize> {
        let idx = self.free_slot_index().ok_or(BackendError::InventoryFull)?;
        let item_id = items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("instance missing".into()))?
            .item_id
            .clone();
        items.move_instance(
            instance_id,
            Some(self.character_id),
            ItemLocation::Inventory {
                character_id: self.character_id,
                slot: idx,
            },
        )?;
        self.slots.insert(
            idx,
            InventorySlot {
                item_id,
                quantity: 1,
                reserved_qty: 0,
                instance_id: Some(instance_id),
            },
        );
        Ok(idx)
    }

    /// `instance_room` first; this fails only when both are full.
    pub fn return_instance(
        &mut self,
        items: &mut ItemStore,
        instance_id: ItemInstanceId,
        source_operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        if self.free_slot_index().is_some() {
            self.add_instance(items, instance_id)?;
            return Ok(());
        }
        if !self.can_fit_pending(1) {
            return Err(BackendError::PendingRewardsFull);
        }
        let item_id = items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("instance missing".into()))?
            .item_id
            .clone();
        let reward_id = Uuid128::random_v4()?;
        items.move_instance(
            instance_id,
            Some(self.character_id),
            ItemLocation::PendingReward {
                character_id: self.character_id,
                reward_id,
            },
        )?;
        self.pending_rewards.push(PendingRewardEntry {
            reward_id,
            source_operation_id,
            item_id,
            quantity: 1,
            instance_id: Some(instance_id),
            created_at_ms: now_ms,
        });
        Ok(())
    }

    /// Counts unreserved available quantity of stackable `item_id`. Unique

    /// Removes a specific unique item instance from inventory (only if unreserved).
    pub fn remove_instance(&mut self, instance_id: ItemInstanceId) -> BackendResult<InventorySlot> {
        let slot_idx = self
            .slots
            .iter()
            .find(|(_, s)| s.instance_id == Some(instance_id))
            .map(|(idx, _)| *idx)
            .ok_or_else(|| {
                BackendError::ItemUnavailable(format!(
                    "instance {} not in character {} inventory",
                    instance_id.to_hyphenated(),
                    self.character_id
                ))
            })?;
        if self.slots[&slot_idx].reserved_qty > 0 {
            return Err(BackendError::ItemUnavailable(format!(
                "instance {} is reserved",
                instance_id.to_hyphenated()
            )));
        }
        self.slots
            .remove(&slot_idx)
            .ok_or_else(|| BackendError::NotFound("slot vanished".into()))
    }

    /// Adds an item reward directly to inventory or spills into the bounded pending reward box.
    pub fn deliver_reward_item(
        &mut self,
        catalog: &BackendCatalog,
        items: &mut ItemStore,
        item_id: &str,
        qty: u32,
        operation_id: OperationId,
        reason: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<bool> {
        let def = catalog
            .items
            .get(item_id)
            .ok_or_else(|| BackendError::NotFound(format!("item {item_id}")))?;
        if def.stackable {
            if self.can_fit_stack(catalog, item_id, qty)? {
                self.add_stack(catalog, item_id, qty)?;
                items.record_tx(
                    operation_id,
                    Some(self.character_id),
                    item_id,
                    None,
                    qty as i32,
                    reason,
                    now_ms,
                );
                return Ok(false);
            }
            if !self.can_fit_pending(1) {
                return Err(BackendError::PendingRewardsFull);
            }
            let reward_id = Uuid128::random_v4()?;
            self.pending_rewards.push(PendingRewardEntry {
                reward_id,
                source_operation_id: operation_id,
                item_id: item_id.to_string(),
                quantity: qty,
                instance_id: None,
                created_at_ms: now_ms,
            });
            items.record_tx(
                operation_id,
                Some(self.character_id),
                item_id,
                None,
                qty as i32,
                format!("{reason}_pending"),
                now_ms,
            );
            return Ok(true);
        }

        // Non-stackable: check capacity across inventory + pending box BEFORE minting!
        let count = qty as usize;
        let free_inv = self.capacity.saturating_sub(self.slots.len());
        let spill = count.saturating_sub(free_inv);
        if !self.can_fit_pending(spill) {
            return Err(BackendError::PendingRewardsFull);
        }
        let mut spilled_any = false;
        for _ in 0..count {
            if let Some(slot_idx) = self.free_slot_index() {
                let inst_id = items.mint_instance(
                    catalog,
                    item_id,
                    self.character_id,
                    ItemLocation::Inventory {
                        character_id: self.character_id,
                        slot: slot_idx,
                    },
                    operation_id,
                    reason,
                    now_ms,
                )?;
                self.slots.insert(
                    slot_idx,
                    InventorySlot {
                        item_id: item_id.to_string(),
                        quantity: 1,
                        reserved_qty: 0,
                        instance_id: Some(inst_id),
                    },
                );
            } else {
                let reward_id = Uuid128::random_v4()?;
                let inst_id = items.mint_instance(
                    catalog,
                    item_id,
                    self.character_id,
                    ItemLocation::PendingReward {
                        character_id: self.character_id,
                        reward_id,
                    },
                    operation_id,
                    format!("{reason}_pending"),
                    now_ms,
                )?;
                self.pending_rewards.push(PendingRewardEntry {
                    reward_id,
                    source_operation_id: operation_id,
                    item_id: item_id.to_string(),
                    quantity: 1,
                    instance_id: Some(inst_id),
                    created_at_ms: now_ms,
                });
                spilled_any = true;
            }
        }
        Ok(spilled_any)
    }

    /// Claims a specific pending reward into inventory once space is available.
    pub fn claim_pending_reward(
        &mut self,
        catalog: &BackendCatalog,
        items: &mut ItemStore,
        reward_id: Uuid128,
    ) -> BackendResult<()> {
        let pos = self
            .pending_rewards
            .iter()
            .position(|r| r.reward_id == reward_id)
            .ok_or_else(|| BackendError::NotFound("pending reward not found".into()))?;
        let entry = self.pending_rewards[pos].clone();
        if let Some(inst_id) = entry.instance_id {
            if self.free_slot_index().is_none() {
                return Err(BackendError::InventoryFull);
            }
            self.add_instance(items, inst_id)?;
        } else {
            self.add_stack(catalog, &entry.item_id, entry.quantity)?;
        }
        self.pending_rewards.remove(pos);
        Ok(())
    }
}
