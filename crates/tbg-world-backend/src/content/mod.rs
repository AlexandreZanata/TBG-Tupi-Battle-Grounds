//! Declarative backend catalog façade, level lookup, and marketplace fee calculation (`BE001`, `C014`).

mod asset_registry;
mod exchange;
mod loader;
mod types;
mod validation;
mod world_cross_validate;

use std::collections::BTreeMap;

pub use exchange::{ExchangeOfferDef, ExchangeResource, MAX_EXCHANGE_COMPONENTS};
pub use types::{
    AbilityDef, BindPolicy, ContentManifest, ContentManifestFile, CraftingRecipeDef,
    CraftingStationDef, CreatureDef, EquipSlot, ItemCategory, ItemDef, ItemQty, LevelCurveRow,
    LootEntryDef, LootMode, LootTableDef, MountEquipmentDef, MountEquipmentSlot, MountSpeciesDef,
    NpcShopDef, NpcShopOfferDef, ProgressionConfig, QuestDef, QuestObjectiveDef,
    QuestObjectiveKind, TerritoryDef, WorldEventDef,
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
    pub events: BTreeMap<String, WorldEventDef>,
    pub seasons: Option<crate::world_events::seasonal::SeasonalEvents>,
    /// Verified authored definitions. The preview's simulation validates their mechanics.
    pub world_bosses: BTreeMap<String, Vec<u8>>,
    pub territories: BTreeMap<String, TerritoryDef>,
    pub progression: ProgressionConfig,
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
