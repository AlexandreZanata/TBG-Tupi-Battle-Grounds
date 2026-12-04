//! Atomic crafting and item upgrade orchestration with server-derived station proximity (`BE011`, `BE012`).

use std::collections::BTreeMap;

use crate::crafting::CraftingReceipt;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, OperationId, TimestampMs, Uuid128};
use crate::items::ItemLocation;
use crate::transactions::{DomainEvent, ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::{MAX_UPGRADE_LEVEL, char_actor, held_by, stackable_item};

impl BackendEngine {
    /// Derives every crafting station in the character's region whose interaction radius contains
    /// the character's authoritative position (clients never assert a station id).
    pub fn nearby_crafting_stations(&self, character_id: CharacterId) -> BackendResult<Vec<&str>> {
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?;
        let stations = self
            .catalog()
            .stations
            .values()
            // ECO03: a counter-bound station serves the Origins workshop, not this engine.
            .filter(|station| station.service_id.is_none())
            .filter(|station| {
                profile.region_id == station.region_id
                    && profile.within_radius_cm(
                        station.x_cm,
                        station.z_cm,
                        station.interaction_radius_cm,
                    )
            })
            .map(|station| station.id.as_str())
            .collect();
        Ok(stations)
    }

    pub fn craft_recipe(
        &mut self,
        character_id: CharacterId,
        recipe_id: &str,
        upgrade_instance_id: Option<ItemInstanceId>,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<CraftingReceipt> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("craft", &(character_id, recipe_id, upgrade_instance_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let catalog = self.content.active().clone();
        let recipe = catalog
            .recipes
            .get(recipe_id)
            .ok_or_else(|| BackendError::NotFound(format!("recipe {recipe_id}")))?;
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound("character".into()))?;
        if profile.level < recipe.required_level {
            return Err(BackendError::LevelTooLow {
                required: recipe.required_level,
                actual: profile.level,
            });
        }
        if let Some(ref req_station) = recipe.station_id {
            let station = catalog.stations.get(req_station).ok_or_else(|| {
                BackendError::ContentValidation(format!(
                    "recipe {recipe_id} references unknown station {req_station}"
                ))
            })?;
            if station.service_id.is_some()
                || profile.region_id != station.region_id
                || !profile.within_radius_cm(
                    station.x_cm,
                    station.z_cm,
                    station.interaction_radius_cm,
                )
            {
                return Err(BackendError::OutOfRange(format!(
                    "recipe {recipe_id} requires proximity to station {req_station}"
                )));
            }
        }

        // Verify ALL inputs, coins, upgrade target, and output space BEFORE ANY mutation!
        let avail_tokens = self.ledger.balance(character_id).available;
        if avail_tokens < recipe.cost_tokens {
            return Err(BackendError::InsufficientFunds {
                available: avail_tokens,
                required: recipe.cost_tokens,
            });
        }
        let inv = self
            .inventories
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        // Inputs are summed per item, so a recipe listing one item twice is
        // checked against what the removal loop will actually take.
        let mut required: BTreeMap<&str, u32> = BTreeMap::new();
        for input in &recipe.inputs {
            let total = required.entry(input.item_id.as_str()).or_insert(0);
            *total = total
                .checked_add(input.qty)
                .ok_or_else(|| BackendError::InvalidInput("recipe input overflows".into()))?;
        }
        for (item_id, qty) in required {
            stackable_item(&catalog, item_id)?;
            let have = inv.count_available(item_id);
            if have < qty {
                return Err(BackendError::InsufficientItems {
                    item_id: item_id.to_owned(),
                    available: have,
                    required: qty,
                });
            }
        }
        if let Some(ref target_item) = recipe.upgrade_target_item_id {
            let inst_id = upgrade_instance_id.ok_or_else(|| {
                BackendError::InvalidInput("upgrade recipe requires upgrade_instance_id".into())
            })?;
            let inst = self
                .items
                .get(inst_id)
                .ok_or_else(|| BackendError::NotFound("upgrade target instance".into()))?;
            if inst.owner_character_id != Some(character_id) || &inst.item_id != target_item {
                return Err(BackendError::InvalidInput(
                    "invalid upgrade target instance".into(),
                ));
            }
            // Only an item the character holds (not one in escrow) can change,
            // and a capped item would burn its inputs for nothing.
            if !held_by(&inst.location, character_id) {
                return Err(BackendError::ItemUnavailable(
                    "upgrade target is in escrow".into(),
                ));
            }
            if inst.upgrade_level >= MAX_UPGRADE_LEVEL {
                return Err(BackendError::InvalidState(
                    "item is already at the upgrade cap".into(),
                ));
            }
        } else if !inv.can_fit_stack(&catalog, &recipe.output_item_id, recipe.output_qty)? {
            return Err(BackendError::InventoryFull);
        }

        // All preconditions verified -> consume inputs + fee + mint/upgrade output atomically.
        if recipe.cost_tokens > 0 {
            self.ledger.debit_to_burn(
                character_id,
                recipe.cost_tokens,
                operation_id,
                "crafting_fee",
                now_ms,
            )?;
        }
        let inv_mut = self.inventories.get_mut(&character_id).unwrap();
        for input in &recipe.inputs {
            inv_mut.remove_stack(&input.item_id, input.qty)?;
            self.items.record_tx(
                operation_id,
                Some(character_id),
                input.item_id.clone(),
                None,
                -(input.qty as i32),
                "craft_input",
                now_ms,
            );
        }

        let (output_instance_id, upgraded_level) = if recipe.upgrade_target_item_id.is_some() {
            let inst_id = upgrade_instance_id.unwrap();
            let inst_mut = self.items.get_mut(inst_id).unwrap();
            inst_mut.upgrade_level = inst_mut
                .upgrade_level
                .saturating_add(1)
                .min(MAX_UPGRADE_LEVEL);
            (Some(inst_id), Some(inst_mut.upgrade_level))
        } else {
            let out_def = &catalog.items[&recipe.output_item_id];
            if out_def.stackable {
                inv_mut.add_stack(&catalog, &recipe.output_item_id, recipe.output_qty)?;
                self.items.record_tx(
                    operation_id,
                    Some(character_id),
                    recipe.output_item_id.clone(),
                    None,
                    recipe.output_qty as i32,
                    "craft_output",
                    now_ms,
                );
                (None, None)
            } else {
                let slot_idx = inv_mut
                    .free_slot_index()
                    .ok_or(BackendError::InventoryFull)?;
                let inst_id = self.items.mint_instance(
                    &catalog,
                    &recipe.output_item_id,
                    character_id,
                    ItemLocation::Inventory {
                        character_id,
                        slot: slot_idx,
                    },
                    operation_id,
                    "craft_output",
                    now_ms,
                )?;
                inv_mut.slots.insert(
                    slot_idx,
                    crate::inventory::InventorySlot {
                        item_id: recipe.output_item_id.clone(),
                        quantity: 1,
                        reserved_qty: 0,
                        instance_id: Some(inst_id),
                    },
                );
                (Some(inst_id), None)
            }
        };

        let receipt = CraftingReceipt {
            receipt_id: Uuid128::random_v4()?,
            operation_id,
            character_id,
            recipe_id: recipe_id.to_string(),
            output_item_id: recipe.output_item_id.clone(),
            output_qty: recipe.output_qty,
            output_instance_id,
            upgraded_level,
            fee_paid: recipe.cost_tokens,
            created_at_ms: now_ms,
        };
        self.crafting_receipts.push(receipt.clone());
        self.metrics.crafts_completed_total += 1;
        self.emit_domain_event(
            operation_id,
            "crafting",
            DomainEvent::ItemCrafted {
                character_id,
                item_id: recipe.output_item_id.clone(),
                qty: recipe.output_qty,
            },
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "craft",
            fp,
            &receipt,
            now_ms,
        )?;
        Ok(receipt)
    }
}
