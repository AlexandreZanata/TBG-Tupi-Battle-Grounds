//! ECO03 Universal Crafting catalog: stations bound to city counters, recipe categories and
//! availability, production stages of items, and the rule that a recipe whose output a system
//! merchant trades can never make goods out of nothing (ECO03-A2). ECO04 adds individual
//! weapons, their upgrades and their repairs at the same stations.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::BackendCatalog;
use super::types::{CraftingRecipeDef, ItemQty};
use crate::error::{BackendError, BackendResult};

/// Wire bounds of one station view (`tbg_world_protocol::MAX_WORKSHOP_RECIPES` and inputs):
/// the recipes a request names by position. Upgrades and repairs are found by what they serve.
pub const MAX_STATION_RECIPES: usize = 32;
/// Most upgrade and repair recipes one station holds.
pub const MAX_STATION_SERVICES: usize = 32;
pub const MAX_RECIPE_INPUTS: usize = 4;
pub const DEFAULT_MAX_BATCH: u16 = 20;
pub const MAX_BATCH_LIMIT: u16 = 50;
pub const MAX_RECIPE_COST: i64 = 10_000;
/// The `item_instances.upgrade_level` bound; a station grants a conservative part of it.
pub const MAX_UPGRADE_LIMIT: u8 = 15;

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
    /// Made at a workshop as an individual instance (ECO04).
    Workshop,
    /// ECO07 productive establishments outside the forge.
    Forestry,
    Quarrying,
    Tanning,
    Weaving,
}

/// The dinosaur slot a mount gear piece occupies (ECO05). Each mount has one of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MountSlot {
    Saddle,
    Head,
    Body,
    Legs,
    Accessory,
}

impl MountSlot {
    pub const ALL: [Self; 5] = [
        Self::Saddle,
        Self::Head,
        Self::Body,
        Self::Legs,
        Self::Accessory,
    ];

    /// The wire and database ordinal: 0 saddle, 1 head, 2 body, 3 legs, 4 accessory.
    pub fn ordinal(self) -> u8 {
        self as u8
    }

    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        Self::ALL.get(usize::from(ordinal)).copied()
    }

    /// The `mount_equipment.slot` value.
    pub fn key(self) -> &'static str {
        match self {
            Self::Saddle => "saddle",
            Self::Head => "head",
            Self::Body => "body",
            Self::Legs => "legs",
            Self::Accessory => "accessory",
        }
    }
}

/// The kind of work a recipe is. Accessories and consumables are not served yet.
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
    /// ADR-0056: one wearable human piece.
    Wear,
}

impl RecipeCategory {
    /// Settled by the Origins workshop today: stackable goods (ECO06: the Botica's
    /// consumables among them), weapons, mount gear and their upgrades and repairs.
    pub fn served(self) -> bool {
        matches!(
            self,
            Self::Refinement
                | Self::Components
                | Self::Consumables
                | Self::Weapons
                | Self::Saddles
                | Self::Armor
                | Self::Upgrade
                | Self::Repair
                | Self::Wear
        )
    }

    /// Recipes that mint one individual instance.
    pub fn equipment(self) -> bool {
        matches!(
            self,
            Self::Weapons | Self::Saddles | Self::Armor | Self::Wear
        )
    }

    /// Upgrade and repair act on one owned instance instead of producing goods.
    pub fn service(self) -> bool {
        matches!(self, Self::Upgrade | Self::Repair)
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
                        || station
                            .max_upgrade
                            .is_some_and(|n| !(1..=MAX_UPGRADE_LIMIT).contains(&n))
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
            let services = served
                .iter()
                .filter(|r| r.category.is_some_and(RecipeCategory::service))
                .count();
            if served.is_empty()
                || served.len() - services > MAX_STATION_RECIPES
                || services > MAX_STATION_SERVICES
            {
                return Err(invalid(&format!("recipe count at {}", station.id)));
            }
            let mut serviced = BTreeSet::new();
            for recipe in served {
                let category = recipe
                    .category
                    .filter(|c| c.served())
                    .ok_or_else(|| invalid(&format!("{} is not served", recipe.id)))?;
                match category {
                    RecipeCategory::Weapons
                    | RecipeCategory::Saddles
                    | RecipeCategory::Armor
                    | RecipeCategory::Wear => self.validate_equipment_recipe(recipe, category)?,
                    RecipeCategory::Upgrade | RecipeCategory::Repair => {
                        // One upgrade and one repair per weapon model, or per wear family, at a
                        // station.
                        let upgrade = category == RecipeCategory::Upgrade;
                        let target = recipe
                            .service_family
                            .as_deref()
                            .unwrap_or(recipe.output_item_id.as_str());
                        if !serviced.insert((upgrade, target))
                            || (upgrade && station.max_upgrade.is_none())
                        {
                            return Err(invalid(&format!("service of {}", recipe.id)));
                        }
                        self.validate_service_recipe(recipe)?;
                    }
                    _ => self.validate_served_recipe(recipe)?,
                }
            }
        }
        Ok(())
    }

    /// Distinct stackable inputs within bounds, and their catalog value.
    fn validate_inputs(&self, recipe: &CraftingRecipeDef, allow_empty: bool) -> BackendResult<i64> {
        let id = &recipe.id;
        let mut inputs = BTreeSet::new();
        let mut given = 0i64;
        for part in &recipe.inputs {
            let value = self
                .stackable(part)
                .filter(|_| inputs.insert(part.item_id.as_str()))
                .ok_or_else(|| invalid(&format!("inputs of {id}")))?;
            given += value;
        }
        if (recipe.inputs.is_empty() && !allow_empty)
            || recipe.inputs.len() > MAX_RECIPE_INPUTS
            || inputs.contains(recipe.output_item_id.as_str())
            || recipe.required_level != 1
            || !(0..=MAX_RECIPE_COST).contains(&recipe.cost_tokens)
        {
            return Err(invalid(&format!("terms of {id}")));
        }
        Ok(given)
    }

    /// The weapon model a weapon recipe makes or a service recipe targets.
    fn weapon(&self, item: &str) -> Option<&super::types::ItemDef> {
        self.items.get(item).filter(|i| {
            i.category == super::types::ItemCategory::Weapon
                && !i.stackable
                && i.max_durability > 0
                && !i.placeholder_visual
        })
    }

    /// ECO05: a mount gear piece with a slot, durability and rigs every coat map knows.
    fn gear(&self, item: &str) -> Option<&super::types::ItemDef> {
        self.items.get(item).filter(|i| {
            i.category == super::types::ItemCategory::MountGear
                && !i.stackable
                && i.max_durability > 0
                && i.mount_slot.is_some()
                && !i.compatible_rigs.is_empty()
                && i.compatible_rigs
                    .iter()
                    .all(|rig| self.mount_rigs.values().any(|known| known == rig))
        })
    }

    /// An individual piece a recipe may make or service: a weapon or mount gear.
    fn individual(&self, item: &str) -> bool {
        self.weapon(item).is_some() || self.gear(item).is_some()
    }

    /// ECO04/ECO05: one individual weapon, saddle or armor piece per operation, from
    /// stackable materials. A saddle recipe makes a saddle; an armor recipe any other slot.
    /// A piece without a fitted model can only be defined unavailable.
    fn validate_equipment_recipe(
        &self,
        recipe: &CraftingRecipeDef,
        category: RecipeCategory,
    ) -> BackendResult<()> {
        self.validate_inputs(recipe, false)?;
        let made = match category {
            RecipeCategory::Weapons => self.weapon(&recipe.output_item_id).is_some(),
            RecipeCategory::Wear => self.wearable(&recipe.output_item_id).is_some(),
            _ => self
                .items
                .get(&recipe.output_item_id)
                .filter(|i| self.gear(&i.id).is_some())
                .is_some_and(|item| {
                    let saddle = item.mount_slot == Some(MountSlot::Saddle);
                    let fits = (category == RecipeCategory::Saddles) == saddle;
                    fits && (!item.placeholder_visual || recipe.status != RecipeStatus::Available)
                }),
        };
        if !made || recipe.output_qty != 1 || recipe.upgrade_target_item_id.is_some() {
            return Err(invalid(&format!("output of {}", recipe.id)));
        }
        Ok(())
    }

    /// ECO04: an upgrade or repair keeps the instance, so its target is its output.
    fn validate_service_recipe(&self, recipe: &CraftingRecipeDef) -> BackendResult<()> {
        let upgrade = recipe.category == Some(RecipeCategory::Upgrade);
        self.validate_inputs(recipe, !upgrade)?;
        if let Some(family) = &recipe.service_family {
            // ADR-0056: a family service names no model; some wearable must belong to it.
            let used = self
                .items
                .values()
                .filter_map(|i| i.wear.as_ref())
                .any(|w| &w.family == family);
            if !used || !recipe.output_item_id.is_empty() || recipe.upgrade_target_item_id.is_some()
            {
                return Err(invalid(&format!("family of {}", recipe.id)));
            }
            return Ok(());
        }
        if !self.individual(&recipe.output_item_id)
            || recipe.output_qty != 1
            || recipe.upgrade_target_item_id.as_deref() != Some(recipe.output_item_id.as_str())
        {
            return Err(invalid(&format!("target of {}", recipe.id)));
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
        let given = self.validate_inputs(recipe, false)?;
        let output = ItemQty {
            item_id: recipe.output_item_id.clone(),
            qty: recipe.output_qty,
        };
        let made = self
            .stackable(&output)
            .ok_or_else(|| invalid(&format!("output of {id}")))?;
        if recipe.upgrade_target_item_id.is_some() {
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
