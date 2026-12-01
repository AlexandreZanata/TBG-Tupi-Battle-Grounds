//! Universal item instances, single-occupancy location invariants, and item transaction audit log.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{BackendCatalog, BindPolicy, EquipSlot};
use crate::error::{BackendError, BackendResult};
use crate::ids::{
    CharacterId, ItemInstanceId, ListingId, MailId, OperationId, TimestampMs, TradeId, Uuid128,
};

/// Single-occupancy physical location of a unique non-stackable item instance (`BE004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemLocation {
    Inventory {
        character_id: CharacterId,
        slot: usize,
    },
    Equipment {
        character_id: CharacterId,
        slot: EquipSlot,
    },
    Storage {
        character_id: CharacterId,
        slot: usize,
    },
    TradeEscrow {
        trade_id: TradeId,
        owner_id: CharacterId,
    },
    MarketEscrow {
        listing_id: ListingId,
        seller_id: CharacterId,
    },
    MailEscrow {
        mail_id: MailId,
        sender_id: CharacterId,
    },
    PendingReward {
        character_id: CharacterId,
        reward_id: Uuid128,
    },
    Destroyed,
}

/// Unique persistent item instance (weapons, armor, mount gear, bound or upgradable items).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub instance_id: ItemInstanceId,
    pub item_id: String,
    pub owner_character_id: Option<CharacterId>,
    pub location: ItemLocation,
    pub durability: u32,
    pub max_durability: u32,
    pub upgrade_level: u8,
    pub bound: bool,
    pub created_at_ms: TimestampMs,
}

/// Append-only audit log entry (`tbg_origins.item_transactions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemTransaction {
    pub operation_id: OperationId,
    pub character_id: Option<CharacterId>,
    pub item_id: String,
    pub instance_id: Option<ItemInstanceId>,
    pub delta_qty: i32,
    pub reason: String,
    pub created_at_ms: TimestampMs,
}

/// Authoritative store for all unique item instances and item mutation audit history.
#[derive(Debug, Default, Clone)]
pub struct ItemStore {
    instances: BTreeMap<ItemInstanceId, ItemInstance>,
    transactions: Vec<ItemTransaction>,
}

impl ItemStore {
    /// Creates a new unique item instance for a non-stackable catalog item.
    pub fn mint_instance(
        &mut self,
        catalog: &BackendCatalog,
        item_id: &str,
        owner: CharacterId,
        location: ItemLocation,
        operation_id: OperationId,
        reason: impl Into<String>,
        now_ms: TimestampMs,
    ) -> BackendResult<ItemInstanceId> {
        let def = catalog
            .items
            .get(item_id)
            .ok_or_else(|| BackendError::NotFound(format!("item_id {item_id}")))?;
        if def.stackable {
            return Err(BackendError::InvalidInput(format!(
                "cannot mint unique instance for stackable item {item_id}"
            )));
        }
        let instance_id = Uuid128::random_v4()?;
        self.instances.insert(
            instance_id,
            ItemInstance {
                instance_id,
                item_id: item_id.to_string(),
                owner_character_id: Some(owner),
                location,
                durability: def.max_durability,
                max_durability: def.max_durability,
                upgrade_level: 0,
                bound: def.bind_policy == BindPolicy::BindOnPickup,
                created_at_ms: now_ms,
            },
        );
        self.record_tx(
            operation_id,
            Some(owner),
            item_id,
            Some(instance_id),
            1,
            reason,
            now_ms,
        );
        Ok(instance_id)
    }

    pub fn get(&self, id: ItemInstanceId) -> Option<&ItemInstance> {
        self.instances.get(&id)
    }

    pub fn get_mut(&mut self, id: ItemInstanceId) -> Option<&mut ItemInstance> {
        self.instances.get_mut(&id)
    }

    /// Moves an instance atomically to a new location (enforcing single-occupancy invariant).
    pub fn move_instance(
        &mut self,
        id: ItemInstanceId,
        new_owner: Option<CharacterId>,
        new_location: ItemLocation,
    ) -> BackendResult<()> {
        let inst = self
            .instances
            .get_mut(&id)
            .ok_or_else(|| BackendError::NotFound(format!("instance {}", id.to_hyphenated())))?;
        if inst.location == ItemLocation::Destroyed {
            return Err(BackendError::ItemUnavailable(
                "item already destroyed".into(),
            ));
        }
        inst.owner_character_id = new_owner;
        inst.location = new_location;
        Ok(())
    }

    pub fn record_tx(
        &mut self,
        operation_id: OperationId,
        character_id: Option<CharacterId>,
        item_id: impl Into<String>,
        instance_id: Option<ItemInstanceId>,
        delta_qty: i32,
        reason: impl Into<String>,
        now_ms: TimestampMs,
    ) {
        self.transactions.push(ItemTransaction {
            operation_id,
            character_id,
            item_id: item_id.into(),
            instance_id,
            delta_qty,
            reason: reason.into(),
            created_at_ms: now_ms,
        });
    }

    pub fn all_instances(&self) -> impl Iterator<Item = &ItemInstance> {
        self.instances.values()
    }

    pub fn transactions(&self) -> &[ItemTransaction] {
        &self.transactions
    }

    /// Computes expected surviving stackable item supply (`item_id -> qty`) from recorded
    /// item transactions (entries with `instance_id == None`).
    pub fn expected_stack_supply(&self) -> BackendResult<BTreeMap<String, u64>> {
        let mut net: BTreeMap<String, i64> = BTreeMap::new();
        for tx in &self.transactions {
            if tx.instance_id.is_none() {
                *net.entry(tx.item_id.clone()).or_insert(0) += i64::from(tx.delta_qty);
            }
        }
        let mut supply = BTreeMap::new();
        for (item_id, qty) in net {
            if qty < 0 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "negative stackable item ledger supply for {item_id}: {qty}"
                )));
            }
            if qty > 0 {
                supply.insert(item_id, qty as u64);
            }
        }
        Ok(supply)
    }
}
