//! Declarative backend catalog façade, level lookup, and marketplace fee calculation (`BE001`, `C014`).

mod asset_registry;
mod chronicles;
mod chronicles_validate;
mod chronicles_world;
mod loader;
mod merchant;
mod production;
mod ranch;
mod types;
mod validation;
mod wear;
mod workshop;
mod world_cross_validate;

use std::collections::BTreeMap;

pub use chronicles::{
    Availability, ChapterDef, ChroniclesMeta, ContractLimits, DialogueDef, Difficulty, GroupRule,
    Localized, MAX_CHRONICLE_ID, MAX_OBJECTIVE_COUNT, MAX_QUEST_STEPS, MAX_STEP_OBJECTIVES,
    ObjectiveDef, QuestCategory, QuestDef, QuestObjectiveKind, RepeatPolicy, RewardDef, RiskNotice,
    StepDef, StepMode, TitleDef, TrustGrant, TrustLevelDef, TrustMilestoneDef, Waypoint,
    WaypointTarget,
};
pub use merchant::{
    BarterOfferDef, MAX_BARTER_SIDE, MAX_MERCHANT_BARTERS, MAX_MERCHANT_STOCK, MAX_MERCHANT_TRADES,
    MerchantDef, MerchantOwnerType, PricingMode, StockMode, TradeOfferDef,
};
pub use production::{
    MAX_MERCHANT_ORDERS, MAX_ORDER_CYCLE_HOURS, MAX_ORDER_LOTS, MAX_ORDER_REWARD_COINS,
    MAX_ORDER_REWARD_ITEMS, MAX_PRODUCTION_PER_HOUR, OrderDef, ProductionDef,
};
pub use ranch::{
    BundleItemDef, BuybackCandidate, BuybackDef, BuybackRefusal, Cost, EquipmentReturn,
    FamilyStatus, MAX_MULTIPLIER_BPS, Payment, RanchDef, RanchFamilyDef, buyback_eligibility,
};
pub use types::{
    AbilityDef, BindPolicy, ContentManifest, ContentManifestFile, CraftingRecipeDef,
    CraftingStationDef, CreatureDef, EquipSlot, HealTarget, ItemCategory, ItemDef, ItemQty,
    LevelCurveRow, LootEntryDef, LootMode, LootTableDef, MountSpeciesDef, NpcShopDef,
    NpcShopOfferDef, ProgressionConfig, TerritoryDef, WorldEventDef,
};
pub use wear::{BodyRegion, HairRule, MAX_WEAR_BAG, WearDef, WearKind, WearSlot, WeightClass};
pub use workshop::{
    DEFAULT_MAX_BATCH, FeeSink, ItemOrigin, MAX_RECIPE_INPUTS, MAX_STATION_RECIPES,
    MAX_UPGRADE_LIMIT, MountSlot, ProductionStage, RecipeCategory, RecipeStatus,
};
pub use world_cross_validate::{WorldCrossValidationReport, canonical_id_key};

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
    /// ADR-0067: chapters, contract limits, trust levels and titles of the Chronicles.
    pub chronicles: ChroniclesMeta,
    pub events: BTreeMap<String, WorldEventDef>,
    pub territories: BTreeMap<String, TerritoryDef>,
    pub progression: ProgressionConfig,
    /// ECO05: each mount coat's rig family, which mount gear declares compatibility with.
    pub mount_rigs: BTreeMap<String, String>,
    /// ADR-0052: ranch counters that sell individual dinosaurs, by service id.
    pub ranches: BTreeMap<String, RanchDef>,
}

impl BackendCatalog {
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
