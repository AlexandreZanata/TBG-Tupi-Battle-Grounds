//! ECO03 Universal Crafting catalog: stations bound to city counters, recipe categories and
//! availability, production stages of items, and the rule that a recipe whose output a system
//! merchant trades can never make goods out of nothing (ECO03-A2).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::BackendCatalog;
use super::types::{CraftingRecipeDef, ItemQty};
use crate::error::{BackendError, BackendResult};

/// Wire bounds of one station view (`tbg_world_protocol::MAX_WORKSHOP_RECIPES` and inputs).
pub const MAX_STATION_RECIPES: usize = 24;
pub const MAX_RECIPE_INPUTS: usize = 4;
pub const DEFAULT_MAX_BATCH: u16 = 20;
pub const MAX_BATCH_LIMIT: u16 = 50;
pub const MAX_RECIPE_COST: i64 = 10_000;

/// Where an item sits in the production chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductionStage {
    Raw,
    Refined,
    Component,
    Product,
}

/// How players obtain an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemOrigin {
    Hunting,
    Gathering,
    Farming,
    Forge,
    Mining,
}

/// The kind of work a recipe is. Only refinement and components are served today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeCategory {
    Refinement,
    Components,
    Weapons,
    Armor,
    Saddles,
    Accessories,
    Consumables,
    Upgrade,
    Repair,
}

impl RecipeCategory {
    /// Stackable outputs settled by the Origins workshop today.
    pub fn served(self) -> bool {
        matches!(self, Self::Refinement | Self::Components)
    }
}

/// Whether a recipe can be crafted now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeStatus {
    #[default]
    Available,
    /// Defined, but an input has no authoritative source in the world yet.
    AwaitingSource,
    Disabled,
}

/// Where a coin cost goes at a system-operated station: a fee kept by the system or coins
/// destroyed. A player-owned workshop would instead receive a transfer (not implemented).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeeSink {
    #[default]
    SystemFee,
    Burn,
}

fn invalid(what: &str) -> BackendError {
    BackendError::ContentValidation(format!("workshop: {what}"))
}

impl BackendCatalog {
    pub(super) fn validate_workshops(&self) -> BackendResult<()> {
        let mut services = BTreeSet::new();
        for station in self.stations.values() {
            match &station.service_id {
                None if station.interaction_radius_cm == 0 => {
                    return Err(invalid(&format!(
                        "{} needs a position or a counter",
                        station.id
                    )));
                }
                None => {}
                Some(service) => {
                    // One position: a bound station stands at its counter only.
                    let batch = station.max_batch.unwrap_or(DEFAULT_MAX_BATCH);
                    if station.interaction_radius_cm != 0
                        || !services.insert(service.as_str())
                        || !(1..=MAX_BATCH_LIMIT).contains(&batch)
                    {
                        return Err(invalid(&format!("binding of {}", station.id)));
                    }
                }
            }
        }
        for station in self.stations.values().filter(|s| s.service_id.is_some()) {
            let served: Vec<_> = self
                .recipes
                .values()
                .filter(|r| r.station_id.as_deref() == Some(station.id.as_str()))
                .collect();
            if served.is_empty() || served.len() > MAX_STATION_RECIPES {
                return Err(invalid(&format!("recipe count at {}", station.id)));
            }
            for recipe in served {
                self.validate_served_recipe(recipe)?;
            }
        }
        Ok(())
    }

    fn stackable(&self, part: &ItemQty) -> Option<i64> {
        let item = self.items.get(&part.item_id)?;
        (item.stackable && (1..=99).contains(&part.qty))
            .then(|| item.base_value * i64::from(part.qty))
    }

    fn validate_served_recipe(&self, recipe: &CraftingRecipeDef) -> BackendResult<()> {
        let id = &recipe.id;
        if !recipe.category.is_some_and(RecipeCategory::served) {
            return Err(invalid(&format!(
                "{id} is not a refinement or component recipe"
            )));
        }
        let mut inputs = BTreeSet::new();
        let mut given = 0i64;
        for part in &recipe.inputs {
            let value = self
                .stackable(part)
                .filter(|_| inputs.insert(part.item_id.as_str()))
                .ok_or_else(|| invalid(&format!("inputs of {id}")))?;
            given += value;
        }
        let output = ItemQty {
            item_id: recipe.output_item_id.clone(),
            qty: recipe.output_qty,
        };
        let made = self
            .stackable(&output)
            .ok_or_else(|| invalid(&format!("output of {id}")))?;
        if recipe.inputs.is_empty()
            || recipe.inputs.len() > MAX_RECIPE_INPUTS
            || inputs.contains(recipe.output_item_id.as_str())
            || recipe.required_level != 1
            || recipe.upgrade_target_item_id.is_some()
            || !(0..=MAX_RECIPE_COST).contains(&recipe.cost_tokens)
        {
            return Err(invalid(&format!("terms of {id}")));
        }
        // ECO03-A2: when a system merchant trades the output, crafting may not create value
        // at catalog prices, so buy inputs → refine → sell can never be a guaranteed profit.
        if self.merchant_trades(&recipe.output_item_id) && made > given + recipe.cost_tokens {
            return Err(invalid(&format!(
                "{id} creates value a merchant would pay for"
            )));
        }
        Ok(())
    }

    /// Whether any system merchant buys, sells or barters the item.
    fn merchant_trades(&self, item: &str) -> bool {
        self.shops
            .values()
            .filter_map(|s| s.merchant.as_ref())
            .any(|m| {
                m.trade(item).is_some()
                    || m.barters
                        .iter()
                        .any(|b| b.inputs.iter().chain(&b.outputs).any(|g| g.item_id == item))
            })
    }
}
