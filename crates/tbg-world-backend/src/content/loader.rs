//! Filesystem bundle loader with manifest SHA-256 verification and unique-key indexing (`BE001`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::error::{BackendError, BackendResult};
use crate::ids::{hex_encode, sha256_bytes};

use super::BackendCatalog;
use super::types::{
    AbilityDef, ContentManifest, CraftingRecipeDef, CraftingStationDef, CreatureDef, ItemDef,
    LootTableDef, NpcShopDef, ProgressionConfig, QuestDef, TerritoryDef, WorldEventDef,
};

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

        let seasons = verified_files
            .get("events/seasons.json")
            .map(|bytes| {
                decode_json::<crate::world_events::seasonal::SeasonalEvents>(
                    bytes,
                    "events/seasons.json",
                )
            })
            .transpose()?;
        if let Some(seasons) = &seasons {
            seasons.validate()?;
        }

        let world_bosses = verified_files
            .iter()
            .filter_map(|(path, bytes)| {
                path.strip_prefix("world_bosses/")
                    .and_then(|name| name.strip_suffix(".json"))
                    .map(|name| (name.to_owned(), bytes.clone()))
            })
            .collect::<BTreeMap<_, _>>();
        if let Some(seasons) = &seasons
            && seasons
                .events
                .iter()
                .filter_map(|event| event.world_boss.as_ref())
                .any(|boss| !world_bosses.contains_key(&boss.id))
        {
            return Err(BackendError::ContentValidation(
                "seasonal boss is missing from the manifest".into(),
            ));
        }
        let catalog = Self {
            seasons,
            world_bosses,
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
