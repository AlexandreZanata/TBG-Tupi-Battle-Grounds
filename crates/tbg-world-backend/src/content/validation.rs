//! Internal referential integrity and economic bounds validation for `BackendCatalog` (`BE001`).

use std::collections::BTreeSet;

use crate::error::{BackendError, BackendResult};

use super::BackendCatalog;
use super::exchange;
use super::types::{BindPolicy, ItemCategory, QuestObjectiveDef, QuestObjectiveKind};

impl BackendCatalog {
    /// Validates internal referential integrity and economic bounds.
    pub fn validate_internal(&self) -> BackendResult<()> {
        self.validate_items()?;
        self.validate_abilities_and_loot()?;
        self.validate_shops_recipes_quests()?;
        self.validate_progression()?;
        Ok(())
    }

    fn validate_items(&self) -> BackendResult<()> {
        if self.items.is_empty() {
            return Err(BackendError::ContentValidation(
                "items catalog cannot be empty".into(),
            ));
        }
        for item in self.items.values() {
            if item.base_value < 0 || item.required_level == 0 {
                return Err(BackendError::ContentValidation(format!(
                    "invalid item bounds for {}",
                    item.id
                )));
            }
            if !item.stackable && item.max_stack != 1 {
                return Err(BackendError::ContentValidation(format!(
                    "non-stackable item {} must have max_stack == 1",
                    item.id
                )));
            }
            if item.stackable && item.max_stack == 0 {
                return Err(BackendError::ContentValidation(format!(
                    "stackable item {} must have max_stack >= 1",
                    item.id
                )));
            }
            if item.stackable && item.bind_policy != BindPolicy::None {
                return Err(BackendError::ContentValidation(format!(
                    "stackable item {} cannot have bind_policy {:?}",
                    item.id, item.bind_policy
                )));
            }
            if item.bind_policy == BindPolicy::BindOnEquip && item.equip_slot.is_none() {
                return Err(BackendError::ContentValidation(format!(
                    "BindOnEquip item {} must define an equip_slot",
                    item.id
                )));
            }
            if matches!(
                item.category,
                ItemCategory::Weapon | ItemCategory::Equipment | ItemCategory::MountGear
            ) && (item.stackable || item.equip_slot.is_none() || item.max_durability == 0)
            {
                return Err(BackendError::ContentValidation(format!(
                    "equippable item {} must be non-stackable with equip_slot and durability",
                    item.id
                )));
            }
            if let Some(gear) = &item.mount_equipment
                && (item.category != ItemCategory::MountGear
                    || gear.mount_families.is_empty()
                    || gear.mount_families.iter().any(|id| {
                        !self.progression.mounts.iter().any(|mount| {
                            mount
                                .species_id
                                .split_once('_')
                                .is_some_and(|(family, _)| family == id)
                                || mount.species_id == *id
                        })
                    }))
            {
                return Err(BackendError::ContentValidation(format!(
                    "invalid mount equipment compatibility for {}",
                    item.id
                )));
            }
            if item.range_cm > 0 || item.cooldown_ticks > 0 || item.reload_ticks > 0 {
                if item.category != ItemCategory::Weapon
                    || item.range_cm == 0
                    || item.cooldown_ticks == 0
                    || item.reload_ticks > item.cooldown_ticks
                {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid ranged combat timings on item {}",
                        item.id
                    )));
                }
            }
        }
        Ok(())
    }

    fn validate_abilities_and_loot(&self) -> BackendResult<()> {
        for ability in self.abilities.values() {
            if let Some(ref item_id) = ability.consumable_item_id {
                let item = self.items.get(item_id).ok_or_else(|| {
                    BackendError::ContentValidation(format!(
                        "ability {} references unknown consumable {}",
                        ability.id, item_id
                    ))
                })?;
                if item.category != ItemCategory::Consumable {
                    return Err(BackendError::ContentValidation(format!(
                        "ability {} consumable {} is not Consumable",
                        ability.id, item_id
                    )));
                }
            }
        }
        for table in self.loot_tables.values() {
            for entry in table.guaranteed.iter().chain(table.entries.iter()) {
                if !self.items.contains_key(&entry.item_id) {
                    return Err(BackendError::ContentValidation(format!(
                        "loot table {} references unknown item {}",
                        table.id, entry.item_id
                    )));
                }
                if entry.min_qty == 0 || entry.max_qty < entry.min_qty || entry.weight == 0 {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid loot entry bounds in {}",
                        table.id
                    )));
                }
            }
        }
        for creature in self.creatures.values() {
            if !self.loot_tables.contains_key(&creature.loot_table_id) {
                return Err(BackendError::ContentValidation(format!(
                    "creature {} references unknown loot_table {}",
                    creature.id, creature.loot_table_id
                )));
            }
            if creature.max_hp == 0 || creature.token_reward < 0 {
                return Err(BackendError::ContentValidation(format!(
                    "invalid stats for creature {}",
                    creature.id
                )));
            }
        }
        Ok(())
    }

    fn validate_shops_recipes_quests(&self) -> BackendResult<()> {
        self.validate_shops()?;
        self.validate_stations_and_recipes()?;
        self.validate_trade_recipe_cycles()?;
        self.validate_quests()?;
        self.validate_events()?;
        Ok(())
    }

    fn validate_shops(&self) -> BackendResult<()> {
        for shop in self.shops.values() {
            if shop.price_revision == 0
                || shop.sell_multiplier_bps > 10_000
                || shop.interaction_radius_cm == 0
                || shop.name.is_empty()
                || shop.name.len() > 64
                || !exchange::valid_key(&shop.id)
                || shop.offers.len() + shop.exchanges.len() > 100
            {
                return Err(BackendError::ContentValidation(format!(
                    "invalid shop config {}",
                    shop.id
                )));
            }
            for offer in &shop.offers {
                if !self.items.get(&offer.item_id).is_some_and(|item| {
                    offer.buy_price > 0
                        && offer.buy_price >= item.market_value()
                        && exchange::quote_labels_fit(
                            [&shop.id, &shop.name, &item.id, &item.name],
                            std::iter::once(item.id.as_str()),
                        )
                }) || offer
                    .initial_stock
                    .is_some_and(|quantity| i32::try_from(quantity).is_err())
                {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid offer {} in shop {}",
                        offer.item_id, shop.id
                    )));
                }
            }
            self.validate_exchanges(shop)?;
        }
        Ok(())
    }

    fn validate_stations_and_recipes(&self) -> BackendResult<()> {
        for station in self.stations.values() {
            if station.region_id.trim().is_empty()
                || station.interaction_radius_cm == 0
                || station.name.is_empty()
                || station.name.len() > 64
                || !exchange::valid_key(&station.id)
                || self.shops.contains_key(&station.id)
            {
                return Err(BackendError::ContentValidation(format!(
                    "invalid crafting station config {}",
                    station.id
                )));
            }
        }
        for recipe in self.recipes.values() {
            if !self.items.contains_key(&recipe.output_item_id)
                || recipe.output_qty == 0
                || recipe.cost_tokens < 0
                || recipe.inputs.is_empty()
                || recipe.inputs.len() + 1 > super::MAX_EXCHANGE_COMPONENTS
                || recipe.required_level == 0
                || recipe.required_level > 100
                || recipe.duration_seconds > 86_400
                || (recipe.duration_seconds > 0 && recipe.upgrade_target_item_id.is_some())
                || !exchange::valid_key(&recipe.id)
                || recipe.name.is_empty()
                || recipe.name.len() > 64
                || recipe.output_qty > 10_000
            {
                return Err(BackendError::ContentValidation(format!(
                    "invalid recipe {}",
                    recipe.id
                )));
            }
            if let Some(ref station_id) = recipe.station_id
                && !self.stations.contains_key(station_id)
            {
                return Err(BackendError::ContentValidation(format!(
                    "recipe {} references unknown station {}",
                    recipe.id, station_id
                )));
            }
            if let Some(ref target_item_id) = recipe.upgrade_target_item_id {
                let target = self.items.get(target_item_id).ok_or_else(|| {
                    BackendError::ContentValidation(format!(
                        "recipe {} references unknown upgrade_target_item_id {target_item_id}",
                        recipe.id
                    ))
                })?;
                if target.stackable
                    || recipe.output_item_id != *target_item_id
                    || recipe.output_qty != 1
                {
                    return Err(BackendError::ContentValidation(format!(
                        "recipe {} upgrade_target_item_id {target_item_id} must match a single non-stackable output",
                        recipe.id
                    )));
                }
            }
            for station in self.stations.values().filter(|station| {
                recipe
                    .station_id
                    .as_ref()
                    .is_none_or(|id| id == &station.id)
            }) {
                if !exchange::quote_labels_fit(
                    [&station.id, &station.name, &recipe.id, &recipe.name],
                    recipe
                        .inputs
                        .iter()
                        .map(|input| input.item_id.as_str())
                        .chain(std::iter::once(recipe.output_item_id.as_str())),
                ) {
                    return Err(BackendError::ContentValidation(format!(
                        "recipe {} exceeds the crafting quote frame budget",
                        recipe.id
                    )));
                }
            }
            for input in &recipe.inputs {
                let Some(def) = self.items.get(&input.item_id) else {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid input {} in recipe {}",
                        input.item_id, recipe.id
                    )));
                };
                if !def.stackable || !(1..=10_000).contains(&input.qty) {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid input {} in recipe {}",
                        input.item_id, recipe.id
                    )));
                }
            }
        }
        Ok(())
    }

    /// All distinct canonical region IDs declared across shops, stations, creatures, events, and territories.
    pub fn known_regions(&self) -> BTreeSet<String> {
        let mut regions = BTreeSet::from(["capital".to_string()]);
        regions.extend(self.shops.values().map(|s| s.region_id.clone()));
        regions.extend(self.stations.values().map(|s| s.region_id.clone()));
        regions.extend(self.creatures.values().map(|c| c.region_id.clone()));
        regions.extend(self.events.values().map(|e| e.region_id.clone()));
        regions.extend(self.territories.values().map(|t| t.region_id.clone()));
        regions
    }

    fn validate_region_keys(&self) -> BackendResult<()> {
        for rid in self.known_regions() {
            let valid = !rid.is_empty()
                && rid.len() <= 64
                && rid.as_bytes()[0].is_ascii_lowercase()
                && rid
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !valid {
                return Err(BackendError::ContentValidation(format!(
                    "region_id {rid:?} must use canonical kebab-case (lowercase ASCII, digits, '-')"
                )));
            }
        }
        Ok(())
    }

    fn validate_quests(&self) -> BackendResult<()> {
        self.validate_region_keys()?;
        let known_regions = self.known_regions();
        let craftable_items: BTreeSet<&str> = self
            .recipes
            .values()
            .map(|r| r.output_item_id.as_str())
            .collect();

        for quest in self.quests.values() {
            if quest.objectives.is_empty() || quest.reward_tokens < 0 || quest.min_level == 0 {
                return Err(BackendError::ContentValidation(format!(
                    "invalid quest {}",
                    quest.id
                )));
            }
            for obj in &quest.objectives {
                self.validate_quest_objective(&quest.id, obj, &known_regions, &craftable_items)?;
            }
            for item in &quest.reward_items {
                if !self.items.contains_key(&item.item_id) || item.qty == 0 {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid reward item {} in quest {}",
                        item.item_id, quest.id
                    )));
                }
            }
        }
        Ok(())
    }

    fn validate_quest_objective(
        &self,
        quest_id: &str,
        obj: &QuestObjectiveDef,
        known_regions: &BTreeSet<String>,
        craftable_items: &BTreeSet<&str>,
    ) -> BackendResult<()> {
        if obj.required_count == 0 {
            return Err(BackendError::ContentValidation(format!(
                "quest {quest_id} objective {:?} has required_count 0",
                obj.kind
            )));
        }
        let target_exists = match obj.kind {
            QuestObjectiveKind::KillCreature => self.creatures.contains_key(&obj.target_id),
            QuestObjectiveKind::CollectItem | QuestObjectiveKind::DeliverItem => {
                self.items.contains_key(&obj.target_id)
            }
            QuestObjectiveKind::VisitRegion => known_regions.contains(obj.target_id.as_str()),
            QuestObjectiveKind::InteractWithNpc => self.shops.contains_key(&obj.target_id),
            QuestObjectiveKind::CraftItem => {
                self.items.contains_key(&obj.target_id)
                    && craftable_items.contains(obj.target_id.as_str())
            }
        };
        if !target_exists {
            return Err(BackendError::ContentValidation(format!(
                "quest {quest_id} objective {:?} references unknown target {}",
                obj.kind, obj.target_id
            )));
        }
        Ok(())
    }

    fn validate_events(&self) -> BackendResult<()> {
        for event in self.events.values() {
            if event.duration_seconds == 0 || event.reward_tokens < 0 {
                return Err(BackendError::ContentValidation(format!(
                    "invalid event {}",
                    event.id
                )));
            }
            for item in &event.reward_items {
                if !self.items.contains_key(&item.item_id) || item.qty == 0 {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid reward item {} in event {}",
                        item.item_id, event.id
                    )));
                }
            }
        }
        Ok(())
    }

    fn validate_progression(&self) -> BackendResult<()> {
        let p = &self.progression;
        if p.levels.is_empty()
            || p.default_inventory_slots == 0
            || p.default_inventory_slots > p.max_inventory_slots
            || p.market_fee_bps > 2_500
        {
            return Err(BackendError::ContentValidation(
                "invalid progression bounds".into(),
            ));
        }
        let mut prev_xp = 0u64;
        for (expected_level, row) in (1u32..).zip(&p.levels) {
            if row.level != expected_level || (expected_level > 1 && row.min_xp <= prev_xp) {
                return Err(BackendError::ContentValidation(format!(
                    "non-monotonic level curve at level {}",
                    row.level
                )));
            }
            prev_xp = row.min_xp;
        }
        Ok(())
    }
}
