//! Stack reservation, release, and reserved consumption for direct trade escrow (`BE003-I04`, `BE008`).

use crate::error::{BackendError, BackendResult};

use super::{CharacterInventory, stack_moved};

impl CharacterInventory {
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
}
