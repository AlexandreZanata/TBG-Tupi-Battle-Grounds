//! Declarative backend content schema types (`BE001`, `C014`).

use serde::{Deserialize, Serialize};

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

/// ECO06: the body a consumable heals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealTarget {
    #[default]
    Human,
    Mount,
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
    /// ECO06: which body a consumable heals; the explorer unless it names a dinosaur.
    #[serde(default)]
    pub heal_target: HealTarget,
    #[serde(default)]
    pub range_cm: u32,
    #[serde(default)]
    pub cooldown_ticks: u32,
    #[serde(default)]
    pub reload_ticks: u32,
    pub visual_asset_id: String,
    #[serde(default)]
    pub placeholder_visual: bool,
    /// ECO03 presentation and provenance; optional for items from earlier bundles.
    #[serde(default)]
    pub name_pt: Option<String>,
    #[serde(default)]
    pub description_en: Option<String>,
    #[serde(default)]
    pub description_pt: Option<String>,
    #[serde(default)]
    pub stage: Option<super::workshop::ProductionStage>,
    #[serde(default)]
    pub origin: Option<super::workshop::ItemOrigin>,
    /// 0 common, 1 uncommon, 2 rare, 3 legendary.
    #[serde(default)]
    pub rarity: u8,
    /// ECO05: the dinosaur slot a mount gear piece occupies.
    #[serde(default)]
    pub mount_slot: Option<super::workshop::MountSlot>,
    /// ECO05: the creature rig families the piece fits (asset registry rig ids).
    #[serde(default)]
    pub compatible_rigs: Vec<String>,
    /// ECO05: the public visual variant within its slot (0 shows nothing of its own).
    #[serde(default)]
    pub gear_visual: u8,
    /// ADR-0056: how an explorer wears the item; absent on everything else.
    #[serde(default)]
    pub wear: Option<super::wear::WearDef>,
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
    /// ADR-0035: the entry drops only from a creature of at least this level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_creature_level: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootTableDef {
    pub id: String,
    pub mode: LootMode,
    pub rolls: u32,
    pub guaranteed: Vec<LootEntryDef>,
    pub entries: Vec<LootEntryDef>,
    /// Additional independent percentage rolls after regular rewards (ADR-0055).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonus: Vec<LootEntryDef>,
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
    /// Legacy worker-prototype position. A `merchant` takes its position from its counter.
    #[serde(default)]
    pub x_cm: i32,
    #[serde(default)]
    pub z_cm: i32,
    #[serde(default)]
    pub interaction_radius_cm: u32,
    pub price_revision: u32,
    /// Legacy worker-prototype sale rate; merchants declare explicit prices instead.
    #[serde(default)]
    pub sell_multiplier_bps: u32,
    #[serde(default)]
    pub offers: Vec<NpcShopOfferDef>,
    /// ECO02 Universal NPC Commerce, served by the Origins authority at a city counter.
    #[serde(default)]
    pub merchant: Option<super::merchant::MerchantDef>,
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
    /// Legacy worker-prototype position. A bound station takes its position from its counter.
    #[serde(default)]
    pub x_cm: i32,
    #[serde(default)]
    pub z_cm: i32,
    #[serde(default)]
    pub interaction_radius_cm: u32,
    /// ECO03: the `SettlementService` whose counter is this station's only position.
    #[serde(default)]
    pub service_id: Option<String>,
    /// Most recipe repetitions one operation may settle at this station.
    #[serde(default)]
    pub max_batch: Option<u16>,
    /// Where a recipe's coin cost goes at a system-operated station.
    #[serde(default)]
    pub fee_sink: super::workshop::FeeSink,
    /// ECO04: the highest upgrade level this station grants; absent where nothing is upgraded.
    #[serde(default)]
    pub max_upgrade: Option<u8>,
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
    /// ECO03: what the station does with this recipe; absent on worker-prototype recipes.
    #[serde(default)]
    pub category: Option<super::workshop::RecipeCategory>,
    #[serde(default)]
    pub status: super::workshop::RecipeStatus,
    /// ADR-0056: an upgrade or repair of every wearable of this family, instead of one model.
    #[serde(default)]
    pub service_family: Option<String>,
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
