//! Declarative backend content catalog loader, SHA-256 verifier, and asset cross-validator.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{hex_encode, sha256_bytes};

/// Eight canonical item categories (`BE004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ItemCategory {
    Resource,
    Consumable,
    Equipment,
    Weapon,
    MountGear,
    QuestItem,
    CurrencyItem,
    RareCollectible,
}

/// When a unique item instance becomes soulbound to its owner (`BE001`, `BE002`, Proposed).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindPolicy {
    /// Never binds; freely tradable, listable, and mailable.
    #[default]
    None,
    /// Binds immediately when minted or granted to a character.
    BindOnPickup,
    /// Binds permanently the first time a character equips the instance.
    BindOnEquip,
}

/// Ten canonical character and mount equipment slots (`BE006`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EquipSlot {
    Weapon,
    Head,
    Chest,
    Legs,
    Hands,
    Feet,
    Accessory1,
    Accessory2,
    MountSaddle,
    MountArmor,
}

/// Loot roll strategy (`BE009`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LootMode {
    WeightedSingle,
    WeightedMulti,
    Independent,
}

/// Six server-event-driven quest objective kinds (`BE015`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestObjectiveKind {
    KillCreature,
    CollectItem,
    DeliverItem,
    VisitRegion,
    InteractWithNpc,
    CraftItem,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentManifestFile {
    pub path: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentManifest {
    pub schema_version: u32,
    pub revision: u32,
    pub files: Vec<ContentManifestFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub category: ItemCategory,
    pub stackable: bool,
    pub max_stack: u32,
    pub base_value: i64,
    pub required_level: u32,
    #[serde(default)]
    pub bind_policy: BindPolicy,
    #[serde(default)]
    pub equip_slot: Option<EquipSlot>,
    #[serde(default)]
    pub max_durability: u32,
    #[serde(default)]
    pub attack_bonus: i32,
    #[serde(default)]
    pub defense_bonus: i32,
    #[serde(default)]
    pub hp_bonus: i32,
    #[serde(default)]
    pub speed_bonus_bps: i32,
    #[serde(default)]
    pub heal_amount: u32,
    #[serde(default)]
    pub range_cm: u32,
    #[serde(default)]
    pub cooldown_ticks: u32,
    #[serde(default)]
    pub reload_ticks: u32,
    pub visual_asset_id: String,
    #[serde(default)]
    pub placeholder_visual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbilityDef {
    pub id: String,
    pub name: String,
    pub cooldown_ms: u64,
    pub cast_time_ms: u64,
    pub range_cm: u32,
    pub damage_multiplier_bps: u32,
    pub heal_amount: u32,
    pub consumable_item_id: Option<String>,
    pub requires_pvp_territory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatureDef {
    pub id: String,
    pub name: String,
    pub region_id: String,
    pub spawn_group: String,
    pub max_hp: u32,
    pub attack: u32,
    pub defense: u32,
    pub xp_reward: u64,
    pub token_reward: i64,
    pub loot_table_id: String,
    pub is_mini_boss: bool,
    pub respawn_seconds: u32,
    pub visual_asset_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootEntryDef {
    pub item_id: String,
    pub weight: u32,
    pub min_qty: u32,
    pub max_qty: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootTableDef {
    pub id: String,
    pub mode: LootMode,
    pub rolls: u32,
    pub guaranteed: Vec<LootEntryDef>,
    pub entries: Vec<LootEntryDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcShopOfferDef {
    pub item_id: String,
    pub buy_price: i64,
    pub initial_stock: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcShopDef {
    pub id: String,
    pub name: String,
    pub region_id: String,
    pub x_cm: i32,
    pub z_cm: i32,
    pub interaction_radius_cm: u32,
    pub price_revision: u32,
    pub sell_multiplier_bps: u32,
    pub offers: Vec<NpcShopOfferDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemQty {
    pub item_id: String,
    pub qty: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingStationDef {
    pub id: String,
    pub name: String,
    pub region_id: String,
    pub x_cm: i32,
    pub z_cm: i32,
    pub interaction_radius_cm: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CraftingRecipeDef {
    pub id: String,
    pub name: String,
    pub required_level: u32,
    pub station_id: Option<String>,
    pub inputs: Vec<ItemQty>,
    pub cost_tokens: i64,
    pub output_item_id: String,
    pub output_qty: u32,
    pub upgrade_target_item_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestObjectiveDef {
    pub kind: QuestObjectiveKind,
    pub target_id: String,
    pub required_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestDef {
    pub id: String,
    pub name: String,
    pub min_level: u32,
    pub objectives: Vec<QuestObjectiveDef>,
    pub reward_xp: u64,
    pub reward_tokens: i64,
    pub reward_items: Vec<ItemQty>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldEventDef {
    pub id: String,
    pub name: String,
    pub region_id: String,
    pub duration_seconds: u64,
    pub min_participation_points: u32,
    pub reward_xp: u64,
    pub reward_tokens: i64,
    pub reward_items: Vec<ItemQty>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerritoryDef {
    pub id: String,
    pub name: String,
    pub region_id: String,
    pub control_points_required: u32,
    pub min_guild_members: usize,
    pub pvp_enabled_by_default: bool,
    pub visual_asset_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountSpeciesDef {
    pub species_id: String,
    pub name: String,
    pub unlock_level: u32,
    pub evolution_xp_thresholds: Vec<u64>,
    pub visual_asset_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelCurveRow {
    pub level: u32,
    pub min_xp: u64,
    pub base_hp: i32,
    pub base_attack: i32,
    pub base_defense: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressionConfig {
    pub max_characters_per_account: usize,
    pub default_inventory_slots: usize,
    pub max_inventory_slots: usize,
    pub default_storage_slots: usize,
    pub max_pending_rewards: usize,
    pub market_fee_bps: u32,
    pub mounts: Vec<MountSpeciesDef>,
    pub levels: Vec<LevelCurveRow>,
}

/// Complete, validated declarative backend content revision (`BE001`).
#[derive(Debug, Clone)]
pub struct BackendCatalog {
    pub revision: u32,
    pub bundle_sha256: [u8; 32],
    pub items: BTreeMap<String, ItemDef>,
    pub abilities: BTreeMap<String, AbilityDef>,
    pub creatures: BTreeMap<String, CreatureDef>,
    pub loot_tables: BTreeMap<String, LootTableDef>,
    pub shops: BTreeMap<String, NpcShopDef>,
    pub stations: BTreeMap<String, CraftingStationDef>,
    pub recipes: BTreeMap<String, CraftingRecipeDef>,
    pub quests: BTreeMap<String, QuestDef>,
    pub events: BTreeMap<String, WorldEventDef>,
    pub territories: BTreeMap<String, TerritoryDef>,
    pub progression: ProgressionConfig,
}

#[derive(Deserialize)]
struct ItemsDoc {
    items: Vec<ItemDef>,
}
#[derive(Deserialize)]
struct AbilitiesDoc {
    abilities: Vec<AbilityDef>,
}
#[derive(Deserialize)]
struct CreaturesDoc {
    creatures: Vec<CreatureDef>,
}
#[derive(Deserialize)]
struct LootTablesDoc {
    loot_tables: Vec<LootTableDef>,
}
#[derive(Deserialize)]
struct ShopsDoc {
    shops: Vec<NpcShopDef>,
}
#[derive(Deserialize)]
struct RecipesDoc {
    #[serde(default)]
    stations: Vec<CraftingStationDef>,
    recipes: Vec<CraftingRecipeDef>,
}
#[derive(Deserialize)]
struct QuestsDoc {
    quests: Vec<QuestDef>,
}
#[derive(Deserialize)]
struct EventsDoc {
    events: Vec<WorldEventDef>,
}
#[derive(Deserialize)]
struct TerritoriesDoc {
    territories: Vec<TerritoryDef>,
}

impl BackendCatalog {
    /// Loads, SHA-256 verifies, and cross-validates a `content/backend` bundle from disk.
    pub fn load_from_dir(root: &Path) -> BackendResult<Self> {
        let manifest_path = root.join("manifest.json");
        let manifest_bytes = fs::read(&manifest_path)
            .map_err(|e| BackendError::ContentValidation(format!("read manifest.json: {e}")))?;
        let manifest: ContentManifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|e| BackendError::ContentValidation(format!("parse manifest.json: {e}")))?;
        if manifest.schema_version != 1 {
            return Err(BackendError::ContentValidation(format!(
                "unsupported content schema_version {}",
                manifest.schema_version
            )));
        }

        let mut verified_files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for entry in &manifest.files {
            if entry.path.contains("..") || Path::new(&entry.path).is_absolute() {
                return Err(BackendError::ContentValidation(format!(
                    "illegal relative content path: {}",
                    entry.path
                )));
            }
            let bytes = fs::read(root.join(&entry.path)).map_err(|e| {
                BackendError::ContentValidation(format!("read {}: {e}", entry.path))
            })?;
            if bytes.len() != entry.bytes {
                return Err(BackendError::ContentValidation(format!(
                    "size mismatch for {}: manifest={}, actual={}",
                    entry.path,
                    entry.bytes,
                    bytes.len()
                )));
            }
            let actual_hex = hex_encode(&sha256_bytes(&bytes));
            if actual_hex != entry.sha256 {
                return Err(BackendError::ContentValidation(format!(
                    "sha256 mismatch for {}: manifest={}, actual={actual_hex}",
                    entry.path, entry.sha256
                )));
            }
            verified_files.insert(entry.path.clone(), bytes);
        }

        let parse = |rel: &str| -> BackendResult<&[u8]> {
            verified_files.get(rel).map(Vec::as_slice).ok_or_else(|| {
                BackendError::ContentValidation(format!("missing required content file {rel}"))
            })
        };

        let items_doc: ItemsDoc = decode_json(parse("items/items.json")?, "items/items.json")?;
        let abilities_doc: AbilitiesDoc = decode_json(
            parse("abilities/abilities.json")?,
            "abilities/abilities.json",
        )?;
        let creatures_doc: CreaturesDoc = decode_json(
            parse("creatures/creatures.json")?,
            "creatures/creatures.json",
        )?;
        let loot_doc: LootTablesDoc = decode_json(
            parse("loot_tables/loot_tables.json")?,
            "loot_tables/loot_tables.json",
        )?;
        let shops_doc: ShopsDoc = decode_json(
            parse("shops/frontier_trader.json")?,
            "shops/frontier_trader.json",
        )?;
        let recipes_doc: RecipesDoc = decode_json(
            parse("crafting_recipes/recipes.json")?,
            "crafting_recipes/recipes.json",
        )?;
        let quests_doc: QuestsDoc = decode_json(
            parse("quests/starter_quests.json")?,
            "quests/starter_quests.json",
        )?;
        let events_doc: EventsDoc = decode_json(
            parse("events/ancestral_hunt.json")?,
            "events/ancestral_hunt.json",
        )?;
        let territories_doc: TerritoriesDoc = decode_json(
            parse("territories/outer_forest_outpost.json")?,
            "territories/outer_forest_outpost.json",
        )?;
        let progression: ProgressionConfig =
            decode_json(parse("progression/levels.json")?, "progression/levels.json")?;

        let catalog = Self {
            revision: manifest.revision,
            bundle_sha256: sha256_bytes(&manifest_bytes),
            items: index_unique(items_doc.items, |d| d.id.clone(), "item")?,
            abilities: index_unique(abilities_doc.abilities, |d| d.id.clone(), "ability")?,
            creatures: index_unique(creatures_doc.creatures, |d| d.id.clone(), "creature")?,
            loot_tables: index_unique(loot_doc.loot_tables, |d| d.id.clone(), "loot_table")?,
            shops: index_unique(shops_doc.shops, |d| d.id.clone(), "shop")?,
            stations: index_unique(recipes_doc.stations, |d| d.id.clone(), "station")?,
            recipes: index_unique(recipes_doc.recipes, |d| d.id.clone(), "recipe")?,
            quests: index_unique(quests_doc.quests, |d| d.id.clone(), "quest")?,
            events: index_unique(events_doc.events, |d| d.id.clone(), "event")?,
            territories: index_unique(territories_doc.territories, |d| d.id.clone(), "territory")?,
            progression,
        };
        catalog.validate_internal()?;
        Ok(catalog)
    }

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
        self.validate_quests()?;
        self.validate_events()?;
        Ok(())
    }

    fn validate_shops(&self) -> BackendResult<()> {
        for shop in self.shops.values() {
            if shop.price_revision == 0 || shop.sell_multiplier_bps > 10_000 {
                return Err(BackendError::ContentValidation(format!(
                    "invalid shop config {}",
                    shop.id
                )));
            }
            for offer in &shop.offers {
                if !self.items.contains_key(&offer.item_id) || offer.buy_price <= 0 {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid offer {} in shop {}",
                        offer.item_id, shop.id
                    )));
                }
            }
        }
        Ok(())
    }

    fn validate_stations_and_recipes(&self) -> BackendResult<()> {
        for station in self.stations.values() {
            if station.region_id.trim().is_empty() || station.interaction_radius_cm == 0 {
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
                if target.stackable {
                    return Err(BackendError::ContentValidation(format!(
                        "recipe {} upgrade_target_item_id {target_item_id} must be non-stackable",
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
                if !def.stackable || input.qty == 0 {
                    return Err(BackendError::ContentValidation(format!(
                        "invalid input {} in recipe {}",
                        input.item_id, recipe.id
                    )));
                }
            }
        }
        Ok(())
    }

    fn known_regions(&self) -> BTreeSet<&str> {
        self.shops
            .values()
            .map(|s| s.region_id.as_str())
            .chain(self.stations.values().map(|s| s.region_id.as_str()))
            .chain(self.creatures.values().map(|c| c.region_id.as_str()))
            .chain(self.events.values().map(|e| e.region_id.as_str()))
            .chain(self.territories.values().map(|t| t.region_id.as_str()))
            .collect()
    }

    fn validate_quests(&self) -> BackendResult<()> {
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
        known_regions: &BTreeSet<&str>,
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

    /// Cross-validates every `visual_asset_id` in this catalog against `assets/registry.json`.
    pub fn validate_against_asset_registry(&self, registry_json: &str) -> BackendResult<usize> {
        #[derive(Deserialize)]
        struct Registry {
            assets: BTreeMap<String, serde_json::Value>,
        }
        let reg: Registry = serde_json::from_str(registry_json)
            .map_err(|e| BackendError::ContentValidation(format!("parse asset registry: {e}")))?;
        let known: BTreeSet<&str> = reg.assets.keys().map(String::as_str).collect();
        let mut checked = 0usize;

        for item in self.items.values() {
            if !known.contains(item.visual_asset_id.as_str()) {
                return Err(BackendError::ContentValidation(format!(
                    "item {} references unknown visual_asset_id {}",
                    item.id, item.visual_asset_id
                )));
            }
            checked += 1;
        }
        for creature in self.creatures.values() {
            if !known.contains(creature.visual_asset_id.as_str()) {
                return Err(BackendError::ContentValidation(format!(
                    "creature {} references unknown visual_asset_id {}",
                    creature.id, creature.visual_asset_id
                )));
            }
            checked += 1;
        }
        for mount in &self.progression.mounts {
            if !known.contains(mount.visual_asset_id.as_str()) {
                return Err(BackendError::ContentValidation(format!(
                    "mount {} references unknown visual_asset_id {}",
                    mount.species_id, mount.visual_asset_id
                )));
            }
            checked += 1;
        }
        for territory in self.territories.values() {
            if !known.contains(territory.visual_asset_id.as_str()) {
                return Err(BackendError::ContentValidation(format!(
                    "territory {} references unknown visual_asset_id {}",
                    territory.id, territory.visual_asset_id
                )));
            }
            checked += 1;
        }
        Ok(checked)
    }

    /// Resolves a character level and base stats from cumulative XP.
    pub fn level_for_xp(&self, xp: u64) -> &LevelCurveRow {
        let mut best = &self.progression.levels[0];
        for row in &self.progression.levels {
            if xp >= row.min_xp {
                best = row;
            } else {
                break;
            }
        }
        best
    }

    /// Computes seller fee in `reward_token` for a marketplace gross price.
    pub fn market_fee(&self, gross_price: i64) -> i64 {
        if gross_price <= 0 || self.progression.market_fee_bps == 0 {
            return 0;
        }
        let bps = i64::from(self.progression.market_fee_bps);
        (gross_price.saturating_mul(bps) + 9_999) / 10_000
    }
}

fn decode_json<T: for<'de> Deserialize<'de>>(bytes: &[u8], label: &str) -> BackendResult<T> {
    serde_json::from_slice(bytes)
        .map_err(|e| BackendError::ContentValidation(format!("parse {label}: {e}")))
}

fn index_unique<T>(
    list: Vec<T>,
    key_fn: impl Fn(&T) -> String,
    kind: &str,
) -> BackendResult<BTreeMap<String, T>> {
    let mut map = BTreeMap::new();
    for item in list {
        let key = key_fn(&item);
        if map.insert(key.clone(), item).is_some() {
            return Err(BackendError::ContentValidation(format!(
                "duplicate {kind} id: {key}"
            )));
        }
    }
    Ok(map)
}
