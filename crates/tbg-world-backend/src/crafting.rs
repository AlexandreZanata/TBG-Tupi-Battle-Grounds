//! Declarative crafting receipts and atomic recipe preconditions (`BE013`).

use serde::{Deserialize, Serialize};

use crate::ids::{CharacterId, ItemInstanceId, OperationId, TimestampMs, Uuid128};

/// Persisted immutable crafting outcome (`tbg_origins.crafting_receipts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingReceipt {
    pub receipt_id: Uuid128,
    pub operation_id: OperationId,
    pub character_id: CharacterId,
    pub recipe_id: String,
    pub output_item_id: String,
    pub output_qty: u32,
    pub output_instance_id: Option<ItemInstanceId>,
    pub upgraded_level: Option<u8>,
    pub fee_paid: i64,
    pub created_at_ms: TimestampMs,
}
