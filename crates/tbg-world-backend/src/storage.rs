//! Personal character bank storage (60 slots) with atomic inventory <-> storage transfers (`BE005`).

use std::collections::BTreeMap;

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId};
use crate::inventory::{CharacterInventory, InventorySlot};
use crate::items::{ItemLocation, ItemStore};

/// Persistent personal bank container for one character.
#[derive(Debug, Clone)]
pub struct PersonalStorage {
    pub character_id: CharacterId,
    pub capacity: usize,
    pub slots: BTreeMap<usize, InventorySlot>,
}

impl PersonalStorage {
    pub fn new(character_id: CharacterId, catalog: &BackendCatalog) -> Self {
        Self {
            character_id,
            capacity: catalog.progression.default_storage_slots,
            slots: BTreeMap::new(),
        }
    }

    fn free_slot(&self) -> Option<usize> {
        (0..self.capacity).find(|idx| !self.slots.contains_key(idx))
    }

    /// Atomically deposits a stackable quantity from inventory into personal storage.
    pub fn deposit_stack(
        &mut self,
        catalog: &BackendCatalog,
        inventory: &mut CharacterInventory,
        item_id: &str,
        qty: u32,
    ) -> BackendResult<()> {
        let def = catalog
            .items
            .get(item_id)
            .ok_or_else(|| BackendError::NotFound(format!("item {item_id}")))?;
        if !def.stackable || qty == 0 {
            return Err(BackendError::InvalidInput("invalid stack deposit".into()));
        }
        if !self.can_fit_stack(def.max_stack, item_id, qty) {
            return Err(BackendError::StorageFull);
        }
        inventory.remove_stack(item_id, qty)?;
        self.insert_stack_unchecked(def.max_stack, item_id, qty);
        Ok(())
    }

    /// Atomically withdraws a stackable quantity from personal storage into inventory.
    pub fn withdraw_stack(
        &mut self,
        catalog: &BackendCatalog,
        inventory: &mut CharacterInventory,
        item_id: &str,
        qty: u32,
    ) -> BackendResult<()> {
        if qty == 0 {
            return Err(BackendError::InvalidInput("qty must be > 0".into()));
        }
        let avail: u32 = self
            .slots
            .values()
            .filter(|s| s.item_id == item_id && s.instance_id.is_none())
            .map(|s| s.quantity)
            .sum();
        if avail < qty {
            return Err(BackendError::InsufficientItems {
                item_id: item_id.to_string(),
                available: avail,
                required: qty,
            });
        }
        if !inventory.can_fit_stack(catalog, item_id, qty)? {
            return Err(BackendError::InventoryFull);
        }
        let mut remaining = qty;
        let mut empty = Vec::new();
        for (&idx, slot) in &mut self.slots {
            if slot.item_id == item_id && slot.instance_id.is_none() {
                let take = remaining.min(slot.quantity);
                slot.quantity -= take;
                remaining -= take;
                if slot.quantity == 0 {
                    empty.push(idx);
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        for idx in empty {
            self.slots.remove(&idx);
        }
        inventory.add_stack(catalog, item_id, qty)?;
        Ok(())
    }

    /// Atomically deposits a unique item instance from inventory into personal storage.
    pub fn deposit_instance(
        &mut self,
        items: &mut ItemStore,
        inventory: &mut CharacterInventory,
        instance_id: ItemInstanceId,
    ) -> BackendResult<usize> {
        let dest = self.free_slot().ok_or(BackendError::StorageFull)?;
        let slot = inventory.remove_instance(instance_id)?;
        items.move_instance(
            instance_id,
            Some(self.character_id),
            ItemLocation::Storage {
                character_id: self.character_id,
                slot: dest,
            },
        )?;
        self.slots.insert(dest, slot);
        Ok(dest)
    }

    /// Atomically withdraws a unique item instance from personal storage into inventory.
    pub fn withdraw_instance(
        &mut self,
        items: &mut ItemStore,
        inventory: &mut CharacterInventory,
        instance_id: ItemInstanceId,
    ) -> BackendResult<usize> {
        if inventory.free_slot_index().is_none() {
            return Err(BackendError::InventoryFull);
        }
        let src = self
            .slots
            .iter()
            .find(|(_, s)| s.instance_id == Some(instance_id))
            .map(|(i, _)| *i)
            .ok_or_else(|| BackendError::NotFound("instance not in storage".into()))?;
        self.slots.remove(&src);
        inventory.add_instance(items, instance_id)
    }

    fn can_fit_stack(&self, max_stack: u32, item_id: &str, qty: u32) -> bool {
        let mut remaining = qty;
        for slot in self.slots.values() {
            if slot.item_id == item_id && slot.instance_id.is_none() {
                remaining = remaining.saturating_sub(max_stack.saturating_sub(slot.quantity));
                if remaining == 0 {
                    return true;
                }
            }
        }
        let free = self.capacity.saturating_sub(self.slots.len());
        free >= remaining.div_ceil(max_stack) as usize
    }

    fn insert_stack_unchecked(&mut self, max_stack: u32, item_id: &str, mut qty: u32) {
        for slot in self.slots.values_mut() {
            if slot.item_id == item_id && slot.instance_id.is_none() && slot.quantity < max_stack {
                let add = qty.min(max_stack - slot.quantity);
                slot.quantity += add;
                qty -= add;
                if qty == 0 {
                    return;
                }
            }
        }
        while qty > 0 {
            if let Some(idx) = self.free_slot() {
                let add = qty.min(max_stack);
                self.slots.insert(
                    idx,
                    InventorySlot {
                        item_id: item_id.to_string(),
                        quantity: add,
                        reserved_qty: 0,
                        instance_id: None,
                    },
                );
                qty -= add;
            } else {
                break;
            }
        }
    }
}
