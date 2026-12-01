//! Authoritative NPC merchant purchases and stack sales with proximity and price revisions (`BE007`, `BE012`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs};
use crate::items::ItemLocation;
use crate::npc_shop::NpcCommerceReceipt;
use crate::transactions::{DomainEvent, ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::{char_actor, stackable_item};

impl BackendEngine {
    /// Buys `qty` units from an NPC merchant after verifying region, proximity, `price_revision`, stock, balance, and space (`BE010`).
    pub fn npc_buy(
        &mut self,
        character_id: CharacterId,
        shop_id: &str,
        item_id: &str,
        qty: u32,
        expected_price_revision: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<NpcCommerceReceipt> {
        self.ensure_db_available()?;
        if qty == 0 {
            return Err(BackendError::InvalidInput("qty must be > 0".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "npc_buy",
            &(character_id, shop_id, item_id, qty, expected_price_revision),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let catalog = self.content.active().clone();
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?
            .clone();
        let shop =
            self.npc_shops
                .validate_access(&catalog, &profile, shop_id, expected_price_revision)?;
        let offer = shop
            .offers
            .iter()
            .find(|o| o.item_id == item_id)
            .ok_or_else(|| {
                BackendError::NotFound(format!("shop {shop_id} has no offer {item_id}"))
            })?;
        let total_cost = offer
            .buy_price
            .checked_mul(i64::from(qty))
            .ok_or_else(|| BackendError::InvalidInput("cost overflow".into()))?;

        // Check wallet & inventory space BEFORE mutating stock or ledger.
        let avail = self.ledger.balance(character_id).available;
        if avail < total_cost {
            return Err(BackendError::InsufficientFunds {
                available: avail,
                required: total_cost,
            });
        }
        let inv = self
            .inventories
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        if !inv.can_fit_stack(&catalog, item_id, qty)? {
            return Err(BackendError::InventoryFull);
        }

        // All preconditions hold -> execute stock, wallet burn, and item grant atomically.
        self.npc_shops.reserve_stock(shop_id, item_id, qty)?;
        self.ledger
            .debit_to_burn(character_id, total_cost, operation_id, "npc_buy", now_ms)?;
        let inv_mut = self.inventories.get_mut(&character_id).unwrap();
        let def = &catalog.items[item_id];
        if def.stackable {
            inv_mut.add_stack(&catalog, item_id, qty)?;
            self.items.record_tx(
                operation_id,
                Some(character_id),
                item_id,
                None,
                qty as i32,
                "npc_buy",
                now_ms,
            );
        } else {
            for _ in 0..qty {
                let slot_idx = inv_mut
                    .free_slot_index()
                    .ok_or(BackendError::InventoryFull)?;
                let inst_id = self.items.mint_instance(
                    &catalog,
                    item_id,
                    character_id,
                    ItemLocation::Inventory {
                        character_id,
                        slot: slot_idx,
                    },
                    operation_id,
                    "npc_buy",
                    now_ms,
                )?;
                inv_mut.slots.insert(
                    slot_idx,
                    crate::inventory::InventorySlot {
                        item_id: item_id.to_string(),
                        quantity: 1,
                        reserved_qty: 0,
                        instance_id: Some(inst_id),
                    },
                );
            }
        }

        self.emit_domain_event(
            operation_id,
            "commerce",
            DomainEvent::NpcInteracted {
                character_id,
                npc_id: shop_id.to_string(),
            },
            now_ms,
        );
        let receipt = NpcCommerceReceipt {
            shop_id: shop_id.to_string(),
            item_id: item_id.to_string(),
            quantity: qty,
            total_tokens: total_cost,
            price_revision: expected_price_revision,
        };
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "npc_buy",
            fp,
            &receipt,
            now_ms,
        )?;
        Ok(receipt)
    }

    /// Sells stackable items to an NPC merchant atomically.
    pub fn npc_sell_stack(
        &mut self,
        character_id: CharacterId,
        shop_id: &str,
        item_id: &str,
        qty: u32,
        expected_price_revision: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<NpcCommerceReceipt> {
        self.ensure_db_available()?;
        if qty == 0 {
            return Err(BackendError::InvalidInput("qty must be > 0".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "npc_sell",
            &(character_id, shop_id, item_id, qty, expected_price_revision),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let catalog = self.content.active().clone();
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?
            .clone();
        let shop =
            self.npc_shops
                .validate_access(&catalog, &profile, shop_id, expected_price_revision)?;
        let item = stackable_item(&catalog, item_id)?;
        if item.category == crate::content::ItemCategory::QuestItem {
            return Err(BackendError::InvalidInput(
                "quest items cannot be sold".into(),
            ));
        }
        let overflow = || BackendError::InvalidInput("sale value overflows".into());
        let unit_sell = (item
            .base_value
            .checked_mul(i64::from(shop.sell_multiplier_bps))
            .ok_or_else(overflow)?
            / 10_000)
            .max(1);
        let payout = unit_sell.checked_mul(i64::from(qty)).ok_or_else(overflow)?;

        self.inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_stack(item_id, qty)?;
        self.items.record_tx(
            operation_id,
            Some(character_id),
            item_id,
            None,
            -(qty as i32),
            "npc_sell",
            now_ms,
        );
        self.ledger
            .credit_from_mint(character_id, payout, operation_id, "npc_sell", now_ms)?;
        let receipt = NpcCommerceReceipt {
            shop_id: shop_id.to_string(),
            item_id: item_id.to_string(),
            quantity: qty,
            total_tokens: payout,
            price_revision: expected_price_revision,
        };
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "npc_sell",
            fp,
            &receipt,
            now_ms,
        )?;
        Ok(receipt)
    }
}
