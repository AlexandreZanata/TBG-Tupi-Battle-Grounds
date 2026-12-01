//! Configurable 30-slot character inventory, reservations, and bounded pending reward box (`BE005`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, OperationId, TimestampMs, Uuid128};
use crate::items::{ItemLocation, ItemStore};

/// Occupied inventory slot holding either a stackable quantity or one unique item instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventorySlot {
    pub item_id: String,
    pub quantity: u32,
    pub reserved_qty: u32,
    pub instance_id: Option<ItemInstanceId>,
}

impl InventorySlot {
    pub const fn available_qty(&self) -> u32 {
        self.quantity.saturating_sub(self.reserved_qty)
    }
}

/// Bounded pending reward entry waiting to be claimed when inventory frees up (`BE005`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingRewardEntry {
    pub reward_id: Uuid128,
    pub source_operation_id: OperationId,
    pub item_id: String,
    pub quantity: u32,
    pub instance_id: Option<ItemInstanceId>,
    pub created_at_ms: TimestampMs,
}

/// Character inventory container with slot capacity, reservations, and bounded pending rewards.
#[derive(Debug, Clone)]
pub struct CharacterInventory {
    pub character_id: CharacterId,
    pub capacity: usize,
    pub max_capacity: usize,
    pub slots: BTreeMap<usize, InventorySlot>,
    pub pending_rewards: Vec<PendingRewardEntry>,
    pub max_pending_rewards: usize,
}

impl CharacterInventory {
    pub fn new(character_id: CharacterId, catalog: &BackendCatalog) -> Self {
        Self {
            character_id,
            capacity: catalog.progression.default_inventory_slots,
            max_capacity: catalog.progression.max_inventory_slots,
            slots: BTreeMap::new(),
            pending_rewards: Vec::new(),
            max_pending_rewards: catalog.progression.max_pending_rewards,
        }
    }

    pub fn free_slot_index(&self) -> Option<usize> {
        (0..self.capacity).find(|idx| !self.slots.contains_key(idx))
    }

    pub fn expand_capacity(&mut self, additional_slots: usize) -> BackendResult<usize> {
        let next = self.capacity.saturating_add(additional_slots);
        if next > self.max_capacity {
            return Err(BackendError::InvalidInput(format!(
                "capacity {next} exceeds max {}",
                self.max_capacity
            )));
        }
        self.capacity = next;
        Ok(self.capacity)
    }

    /// Checks whether `qty` units of stackable `item_id` can fit without mutating state.
    pub fn can_fit_stack(
        &self,
        catalog: &BackendCatalog,
        item_id: &str,
        qty: u32,
    ) -> BackendResult<bool> {
        let def = catalog
            .items
            .get(item_id)
            .ok_or_else(|| BackendError::NotFound(format!("item {item_id}")))?;
        if !def.stackable {
            let needed_slots = qty as usize;
            let free = self.capacity.saturating_sub(self.slots.len());
            return Ok(free >= needed_slots);
        }
        let mut remaining = qty;
        for slot in self.slots.values() {
            if slot.item_id == item_id && slot.instance_id.is_none() {
                let space = def.max_stack.saturating_sub(slot.quantity);
                remaining = remaining.saturating_sub(space);
                if remaining == 0 {
                    return Ok(true);
                }
            }
        }
        let free_slots = self.capacity.saturating_sub(self.slots.len());
        let slots_needed = remaining.div_ceil(def.max_stack) as usize;
        Ok(free_slots >= slots_needed)
    }

    /// Adds stackable items into existing partial stacks first, then empty slots.
    pub fn add_stack(
        &mut self,
        catalog: &BackendCatalog,
        item_id: &str,
        qty: u32,
    ) -> BackendResult<()> {
        if qty == 0 {
            return Err(BackendError::InvalidInput("quantity must be > 0".into()));
        }
        let def = catalog
            .items
            .get(item_id)
            .ok_or_else(|| BackendError::NotFound(format!("item {item_id}")))?;
        if !def.stackable {
            return Err(BackendError::InvalidInput(format!(
                "item {item_id} is non-stackable"
            )));
        }
        if !self.can_fit_stack(catalog, item_id, qty)? {
            return Err(BackendError::InventoryFull);
        }
        let mut remaining = qty;
        for slot in self.slots.values_mut() {
            if slot.item_id == item_id
                && slot.instance_id.is_none()
                && slot.quantity < def.max_stack
            {
                let add = remaining.min(def.max_stack - slot.quantity);
                slot.quantity += add;
                remaining -= add;
                if remaining == 0 {
                    return Ok(());
                }
            }
        }
        while remaining > 0 {
            let idx = self.free_slot_index().ok_or(BackendError::InventoryFull)?;
            let add = remaining.min(def.max_stack);
            self.slots.insert(
                idx,
                InventorySlot {
                    item_id: item_id.to_string(),
                    quantity: add,
                    reserved_qty: 0,
                    instance_id: None,
                },
            );
            remaining -= add;
        }
        Ok(())
    }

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

    /// Free inventory slots plus free pending-box entries: how many unique
    /// instances could come back here.
    pub fn instance_room(&self) -> usize {
        self.capacity.saturating_sub(self.slots.len())
            + self
                .max_pending_rewards
                .saturating_sub(self.pending_rewards.len())
    }

    /// Return an owned instance from escrow: into a free slot, else into the
    /// pending box, so a slot taken meanwhile never strands it. Check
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
    /// instances are never part of a stack: they move only by instance id.
    pub fn count_available(&self, item_id: &str) -> u32 {
        self.slots
            .values()
            .filter(|s| s.item_id == item_id && s.instance_id.is_none())
            .map(InventorySlot::available_qty)
            .sum()
    }

    /// Removes `qty` unreserved stackable units of `item_id` atomically.
    pub fn remove_stack(&mut self, item_id: &str, qty: u32) -> BackendResult<()> {
        if qty == 0 {
            return Err(BackendError::InvalidInput("quantity must be > 0".into()));
        }
        let avail = self.count_available(item_id);
        if avail < qty {
            return Err(BackendError::InsufficientItems {
                item_id: item_id.to_string(),
                available: avail,
                required: qty,
            });
        }
        let mut remaining = qty;
        let mut empty_slots = Vec::new();
        for (&idx, slot) in &mut self.slots {
            if slot.item_id == item_id && slot.instance_id.is_none() && slot.available_qty() > 0 {
                let take = remaining.min(slot.available_qty());
                slot.quantity -= take;
                remaining -= take;
                if slot.quantity == 0 {
                    empty_slots.push(idx);
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        for idx in empty_slots {
            self.slots.remove(&idx);
        }
        stack_moved(item_id, remaining)
    }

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

    /// Reserves `qty` units of a stackable item (prevents double-spending across concurrent flows).
    pub fn reserve_stack(&mut self, item_id: &str, qty: u32) -> BackendResult<()> {
        let avail = self.count_available(item_id);
        if avail < qty {
            return Err(BackendError::InsufficientItems {
                item_id: item_id.to_string(),
                available: avail,
                required: qty,
            });
        }
        let mut remaining = qty;
        for slot in self.slots.values_mut() {
            if slot.item_id == item_id && slot.instance_id.is_none() && slot.available_qty() > 0 {
                let take = remaining.min(slot.available_qty());
                slot.reserved_qty += take;
                remaining -= take;
                if remaining == 0 {
                    break;
                }
            }
        }
        stack_moved(item_id, remaining)
    }

    /// Releases previously reserved stackable units.
    pub fn release_stack(&mut self, item_id: &str, qty: u32) {
        let mut remaining = qty;
        for slot in self.slots.values_mut() {
            // Instance reservations are released by instance, never by item id.
            if slot.item_id == item_id && slot.instance_id.is_none() && slot.reserved_qty > 0 {
                let release = remaining.min(slot.reserved_qty);
                slot.reserved_qty -= release;
                remaining -= release;
                if remaining == 0 {
                    break;
                }
            }
        }
    }

    /// Consumes previously reserved stackable units atomically.
    pub fn consume_reserved_stack(&mut self, item_id: &str, qty: u32) -> BackendResult<()> {
        let total_reserved: u32 = self
            .slots
            .values()
            .filter(|s| s.item_id == item_id && s.instance_id.is_none())
            .map(|s| s.reserved_qty)
            .sum();
        if total_reserved < qty {
            return Err(BackendError::InsufficientItems {
                item_id: item_id.to_string(),
                available: total_reserved,
                required: qty,
            });
        }
        let mut remaining = qty;
        let mut empty_slots = Vec::new();
        for (&idx, slot) in &mut self.slots {
            if slot.item_id == item_id && slot.instance_id.is_none() && slot.reserved_qty > 0 {
                let take = remaining.min(slot.reserved_qty);
                slot.reserved_qty -= take;
                slot.quantity -= take;
                remaining -= take;
                if slot.quantity == 0 {
                    empty_slots.push(idx);
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        for idx in empty_slots {
            self.slots.remove(&idx);
        }
        Ok(())
    }

    /// Moves or swaps slots within inventory, keeping `ItemLocation` synchronized.
    pub fn move_slot(
        &mut self,
        items: &mut ItemStore,
        from: usize,
        to: usize,
    ) -> BackendResult<()> {
        if from >= self.capacity || to >= self.capacity || from == to {
            return Err(BackendError::InvalidInput("invalid slot indices".into()));
        }
        let from_slot = self
            .slots
            .remove(&from)
            .ok_or_else(|| BackendError::NotFound(format!("empty source slot {from}")))?;
        let to_slot = self.slots.remove(&to);

        if let Some(inst) = from_slot.instance_id {
            items.move_instance(
                inst,
                Some(self.character_id),
                ItemLocation::Inventory {
                    character_id: self.character_id,
                    slot: to,
                },
            )?;
        }
        if let Some(ref dest) = to_slot {
            if let Some(inst) = dest.instance_id {
                items.move_instance(
                    inst,
                    Some(self.character_id),
                    ItemLocation::Inventory {
                        character_id: self.character_id,
                        slot: from,
                    },
                )?;
            }
        }
        self.slots.insert(to, from_slot);
        if let Some(dest) = to_slot {
            self.slots.insert(from, dest);
        }
        Ok(())
    }

    /// Splits `amount` units from an unreserved stack slot into a target empty slot.
    pub fn split_stack(&mut self, from: usize, to: usize, amount: u32) -> BackendResult<()> {
        if from >= self.capacity || to >= self.capacity || from == to || amount == 0 {
            return Err(BackendError::InvalidInput(
                "invalid split parameters".into(),
            ));
        }
        if self.slots.contains_key(&to) {
            return Err(BackendError::InvalidState(
                "destination slot occupied".into(),
            ));
        }
        let src = self
            .slots
            .get_mut(&from)
            .ok_or_else(|| BackendError::NotFound(format!("empty slot {from}")))?;
        if src.instance_id.is_some() || src.available_qty() <= amount {
            return Err(BackendError::InvalidInput(
                "cannot split requested amount".into(),
            ));
        }
        src.quantity -= amount;
        let item_id = src.item_id.clone();
        self.slots.insert(
            to,
            InventorySlot {
                item_id,
                quantity: amount,
                reserved_qty: 0,
                instance_id: None,
            },
        );
        Ok(())
    }

    /// Merges two unreserved stack slots of the same `item_id` respecting `max_stack`.
    pub fn merge_slots(
        &mut self,
        catalog: &BackendCatalog,
        from: usize,
        to: usize,
    ) -> BackendResult<()> {
        if from == to || !self.slots.contains_key(&from) || !self.slots.contains_key(&to) {
            return Err(BackendError::InvalidInput("invalid merge slots".into()));
        }
        let (item_id, src_avail) = {
            let src = &self.slots[&from];
            let dst = &self.slots[&to];
            if src.item_id != dst.item_id || src.instance_id.is_some() || dst.instance_id.is_some()
            {
                return Err(BackendError::InvalidInput("slots cannot be merged".into()));
            }
            (src.item_id.clone(), src.available_qty())
        };
        let max_stack = catalog
            .items
            .get(&item_id)
            .ok_or_else(|| BackendError::NotFound(item_id.clone()))?
            .max_stack;
        let dst_space = max_stack.saturating_sub(self.slots[&to].quantity);
        let moved = src_avail.min(dst_space);
        if moved == 0 {
            return Ok(());
        }
        self.slots.get_mut(&to).unwrap().quantity += moved;
        let src_empty = {
            let src = self.slots.get_mut(&from).unwrap();
            src.quantity -= moved;
            src.quantity == 0
        };
        if src_empty {
            self.slots.remove(&from);
        }
        Ok(())
    }

    /// Destroys an unreserved item slot permanently.
    pub fn destroy_slot(
        &mut self,
        items: &mut ItemStore,
        slot_index: usize,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let slot = self
            .slots
            .get(&slot_index)
            .ok_or_else(|| BackendError::NotFound(format!("slot {slot_index}")))?;
        if slot.reserved_qty > 0 {
            return Err(BackendError::ItemUnavailable(
                "cannot destroy reserved slot".into(),
            ));
        }
        let removed = self.slots.remove(&slot_index).unwrap();
        if let Some(inst) = removed.instance_id {
            items.move_instance(inst, None, ItemLocation::Destroyed)?;
        }
        items.record_tx(
            operation_id,
            Some(self.character_id),
            removed.item_id,
            removed.instance_id,
            -(removed.quantity as i32),
            "destroy_slot",
            now_ms,
        );
        Ok(())
    }

    /// Checks whether `extra_entries` can fit in the bounded pending reward box.
    pub fn can_fit_pending(&self, extra_entries: usize) -> bool {
        self.pending_rewards.len().saturating_add(extra_entries) <= self.max_pending_rewards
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

/// Every stack operation moves exactly what was checked; anything left over
/// means the check and the move disagreed and the caller must not continue.
fn stack_moved(item_id: &str, remaining: u32) -> BackendResult<()> {
    if remaining == 0 {
        Ok(())
    } else {
        Err(BackendError::EconomyInvariantViolation(format!(
            "{remaining} units of {item_id} left unmoved"
        )))
    }
}
