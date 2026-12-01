//! Character 30-60 slot inventory, bounded pending reward box, and slot façade (`BE003`).

mod instances;
mod reservations;
mod stacks;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, OperationId, TimestampMs, Uuid128};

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

    /// instances are never part of a stack: they move only by instance id.
    pub fn count_available(&self, item_id: &str) -> u32 {
        self.slots
            .values()
            .filter(|s| s.item_id == item_id && s.instance_id.is_none())
            .map(InventorySlot::available_qty)
            .sum()
    }

    /// Checks whether `extra_entries` can fit in the bounded pending reward box.
    pub fn can_fit_pending(&self, extra_entries: usize) -> bool {
        self.pending_rewards.len().saturating_add(extra_entries) <= self.max_pending_rewards
    }
}

/// means the check and the move disagreed and the caller must not continue.
pub(super) fn stack_moved(item_id: &str, remaining: u32) -> BackendResult<()> {
    if remaining == 0 {
        Ok(())
    } else {
        Err(BackendError::EconomyInvariantViolation(format!(
            "{remaining} units of {item_id} left unmoved"
        )))
    }
}
