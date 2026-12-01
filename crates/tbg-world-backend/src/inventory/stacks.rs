//! Stackable inventory operations: fit checks, add/remove, move, split, merge, and destroy (`BE003`).

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{OperationId, TimestampMs};
use crate::items::{ItemLocation, ItemStore};

use super::{CharacterInventory, InventorySlot, stack_moved};

impl CharacterInventory {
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
        if let Some(ref dest) = to_slot
            && let Some(inst) = dest.instance_id
        {
            items.move_instance(
                inst,
                Some(self.character_id),
                ItemLocation::Inventory {
                    character_id: self.character_id,
                    slot: from,
                },
            )?;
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
}
