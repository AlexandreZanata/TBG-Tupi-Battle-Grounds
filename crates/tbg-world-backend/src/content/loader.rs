//! Filesystem bundle loader with manifest SHA-256 verification and unique-key indexing (`BE001`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::error::{BackendError, BackendResult};
use crate::ids::{hex_encode, sha256_bytes};

use super::types::{
    AbilityDef, ContentManifest, CraftingRecipeDef, CraftingStationDef, CreatureDef, ItemDef,
    LootTableDef, NpcShopDef, ProgressionConfig, TerritoryDef, WorldEventDef,
};
use super::{BackendCatalog, ChroniclesMeta, QuestDef};

/// The first backend manifest revision whose `quests/` files use the Chronicles shape (ADR-0067).
const CHRONICLES_MANIFEST_REVISION: u32 = 16;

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
        // Every manifest file under `shops/` holds shops; a new merchant is a new file.
        let mut shops_doc = ShopsDoc { shops: Vec::new() };
        for (path, bytes) in verified_files
            .iter()
            .filter(|(p, _)| p.starts_with("shops/"))
        {
            let doc: ShopsDoc = decode_json(bytes, path)?;
            shops_doc.shops.extend(doc.shops);
        }
        parse("shops/frontier_trader.json")?;
        let recipes_doc: RecipesDoc = decode_json(
            parse("crafting_recipes/recipes.json")?,
            "crafting_recipes/recipes.json",
        )?;
        // ADR-0067: every manifest file under `quests/` holds quests, except the meta document;
        // a new chapter or chain is a new file. A release rolls out by migrating with the new
        // binary against the previous bundle, so that bundle must still load. Bundles before
        // `CHRONICLES_MANIFEST_REVISION` carry only the pre-Chronicles sample quests in the old
        // shape, which the quest engine never served; they load with no quests.
        let mut quests_doc = QuestsDoc { quests: Vec::new() };
        if manifest.revision >= CHRONICLES_MANIFEST_REVISION {
            for (path, bytes) in verified_files
                .iter()
                .filter(|(p, _)| p.starts_with("quests/") && p.as_str() != "quests/meta.json")
            {
                let doc: QuestsDoc = decode_json(bytes, path)?;
                quests_doc.quests.extend(doc.quests);
            }
        }
        let chronicles: ChroniclesMeta = match verified_files.get("quests/meta.json") {
            Some(bytes) => decode_json(bytes, "quests/meta.json")?,
            None => ChroniclesMeta::default(),
        };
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
        // ECO05: optional until a bundle ships mount gear.
        #[derive(Deserialize)]
        struct RigsDoc {
            rigs: BTreeMap<String, String>,
        }
        let mount_rigs = match verified_files.get("mount_gear/rigs.json") {
            Some(bytes) => decode_json::<RigsDoc>(bytes, "mount_gear/rigs.json")?.rigs,
            None => BTreeMap::new(),
        };
        // ADR-0052: every manifest file under `ranch/` holds ranch counters.
        let mut ranches = Vec::new();
        for (path, bytes) in verified_files
            .iter()
            .filter(|(p, _)| p.starts_with("ranch/"))
        {
            ranches.extend(decode_json::<super::ranch::RanchDoc>(bytes, path)?.ranches);
        }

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
            chronicles,
            events: index_unique(events_doc.events, |d| d.id.clone(), "event")?,
            territories: index_unique(territories_doc.territories, |d| d.id.clone(), "territory")?,
            progression,
            mount_rigs,
            ranches: index_unique(ranches, |d| d.id.clone(), "ranch")?,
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
