//! Cross-validation between world `content/` JSON, backend `content/backend/`, and `assets/registry.json` (`BE25` F8).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{hex_encode, sha256_bytes};

use super::{BackendCatalog, ItemCategory};

/// Normalizes kebab-case (`besta-tupi`, `capybara-elder`) and snake_case (`besta_tupi`, `capybara_elder`)
/// into one canonical lookup key so world JSON and backend economy JSON share a single namespace.
pub fn canonical_id_key(id: &str) -> String {
    id.trim().to_ascii_lowercase().replace('-', "_")
}

/// Summary of a successful cross-validation across world, backend, and asset catalogs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldCrossValidationReport {
    pub regions_verified: usize,
    pub world_species_verified: usize,
    pub world_weapons_verified: usize,
    pub asset_refs_verified: usize,
    /// ADR-0067: Chronicles quests resolved against residents, places, spawns and risk tiers.
    pub chronicle_quests_verified: usize,
}

#[derive(Deserialize)]
struct WorldCatalogManifest {
    entries: Vec<WorldCatalogEntry>,
}

#[derive(Deserialize)]
struct WorldCatalogEntry {
    path: String,
    kind: String,
    id: String,
    sha256: String,
}

#[derive(Deserialize)]
struct WorldRegionDoc {
    id: String,
    #[serde(default)]
    species: Vec<WorldSpeciesDoc>,
}

#[derive(Deserialize)]
struct WorldSpeciesDoc {
    id: String,
    #[serde(default)]
    elite: Option<WorldEliteDoc>,
}

#[derive(Deserialize)]
struct WorldEliteDoc {
    id: String,
}

#[derive(Deserialize)]
struct WorldMountDoc {
    id: String,
    #[serde(default)]
    weapon: Option<WorldWeaponDoc>,
    #[serde(default)]
    arsenal: Vec<WorldWeaponDoc>,
}

#[derive(Deserialize)]
struct WorldWeaponDoc {
    id: String,
    range_cm: u32,
    damage_hp: i32,
    cooldown_ticks: u32,
    reload_ticks: u32,
}

impl BackendCatalog {
    /// Cross-validates this backend catalog against the world simulation `content/` tree
    /// and (when provided) `assets/registry.json` (`BE25` F8).
    ///
    /// Checks:
    /// 1. Every entry listed in `world_content_dir/catalog.json` exists and matches its SHA-256.
    /// 2. Every `region_id` referenced by the backend exists as a `kind == "region"` world region.
    /// 3. Every world region fauna species (and elite) resolves to a backend creature with matching `region_id`.
    /// 4. Every world mount `weapon` block resolves to a backend `Weapon` item with identical
    ///    `damage_hp == attack_bonus`, `range_cm`, `cooldown_ticks`, and `reload_ticks`.
    /// 5. Every non-placeholder backend `Weapon` defines positive ranged combat stats.
    /// 6. Every `visual_asset_id` exists in `assets/registry.json` (when passed).
    /// 7. Every Chronicles quest resolves against world residents, places, spawns and risk
    ///    tiers, and the chapter chain and contract caps hold (`ADR-0067`).
    pub fn validate_against_world_and_assets(
        &self,
        world_content_dir: &Path,
        assets_registry_json: Option<&str>,
    ) -> BackendResult<WorldCrossValidationReport> {
        let manifest_path = world_content_dir.join("catalog.json");
        let manifest_raw = fs::read_to_string(&manifest_path).map_err(|e| {
            BackendError::ContentValidation(format!(
                "read world catalog {}: {e}",
                manifest_path.display()
            ))
        })?;
        let manifest: WorldCatalogManifest = serde_json::from_str(&manifest_raw).map_err(|e| {
            BackendError::ContentValidation(format!("parse world catalog.json: {e}"))
        })?;

        let mut world_regions = BTreeSet::new();
        let mut region_entries = Vec::new();
        let mut mount_entries = Vec::new();

        for entry in &manifest.entries {
            if entry.path.contains("..") || Path::new(&entry.path).is_absolute() {
                return Err(BackendError::ContentValidation(format!(
                    "illegal world catalog path '{}'",
                    entry.path
                )));
            }
            let full = world_content_dir.join(&entry.path);
            let bytes = fs::read(&full).map_err(|e| {
                BackendError::ContentValidation(format!(
                    "missing world content file {}: {e}",
                    full.display()
                ))
            })?;
            let actual_sha = hex_encode(&sha256_bytes(&bytes));
            if actual_sha != entry.sha256 {
                return Err(BackendError::ContentValidation(format!(
                    "world catalog SHA-256 mismatch for '{}': expected {}, got {actual_sha}",
                    entry.path, entry.sha256
                )));
            }
            match entry.kind.as_str() {
                "region" => {
                    world_regions.insert(entry.id.clone());
                    region_entries.push((entry.id.clone(), bytes));
                }
                "mount" => mount_entries.push((entry.id.clone(), bytes)),
                _ => {}
            }
        }

        // 1. Every backend region must exist in world catalog.json (single kebab-case namespace).
        let backend_regions = self.known_regions();
        for rid in &backend_regions {
            if !world_regions.contains(rid) {
                return Err(BackendError::ContentValidation(format!(
                    "backend references region '{rid}' which does not exist in world catalog.json"
                )));
            }
        }

        // Build canonical lookup maps for backend creatures & items.
        let creatures_by_key: BTreeMap<String, &super::CreatureDef> = self
            .creatures
            .values()
            .map(|c| (canonical_id_key(&c.id), c))
            .collect();
        let items_by_key: BTreeMap<String, &super::ItemDef> = self
            .items
            .values()
            .map(|i| (canonical_id_key(&i.id), i))
            .collect();

        // 2. Every world region species & elite must resolve to a backend creature whose home
        // region actually hosts that species (multi-region species across ADR-0065/0066 allowed).
        let mut world_species_verified = 0usize;
        let mut species_regions: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (expected_id, bytes) in &region_entries {
            let doc: WorldRegionDoc = serde_json::from_slice(bytes).map_err(|e| {
                BackendError::ContentValidation(format!("parse world region '{expected_id}': {e}"))
            })?;
            if doc.id != *expected_id {
                return Err(BackendError::ContentValidation(format!(
                    "world region file id '{}' does not match catalog entry '{expected_id}'",
                    doc.id
                )));
            }
            for sp in &doc.species {
                verify_world_species(&creatures_by_key, &mut species_regions, &doc.id, &sp.id)?;
                world_species_verified += 1;
                if let Some(elite) = &sp.elite {
                    verify_world_species(
                        &creatures_by_key,
                        &mut species_regions,
                        &doc.id,
                        &elite.id,
                    )?;
                    world_species_verified += 1;
                }
            }
        }
        for (key, regions) in &species_regions {
            let creature = creatures_by_key[key];
            if !regions.contains(&creature.region_id) {
                return Err(BackendError::ContentValidation(format!(
                    "backend creature '{}' is assigned to '{}', which does not host it (world regions: {:?})",
                    creature.id, creature.region_id, regions
                )));
            }
        }

        // 3. Every world mount weapon block must match its backend Weapon definition (ADR-0028).
        let mut world_weapons_verified = 0usize;
        for (mount_id, bytes) in &mount_entries {
            let doc: WorldMountDoc = serde_json::from_slice(bytes).map_err(|e| {
                BackendError::ContentValidation(format!("parse world mount '{mount_id}': {e}"))
            })?;
            for weapon in doc.weapon.iter().chain(&doc.arsenal) {
                let key = canonical_id_key(&weapon.id);
                let item = items_by_key.get(&key).ok_or_else(|| {
                    BackendError::ContentValidation(format!(
                        "world mount '{}' weapon '{}' has no matching backend item (canonical key '{key}')",
                        doc.id, weapon.id
                    ))
                })?;
                if item.category != ItemCategory::Weapon {
                    return Err(BackendError::ContentValidation(format!(
                        "world weapon '{}' matched backend item '{}' which is {:?}, expected Weapon",
                        weapon.id, item.id, item.category
                    )));
                }
                if item.attack_bonus != weapon.damage_hp
                    || item.range_cm != weapon.range_cm
                    || item.cooldown_ticks != weapon.cooldown_ticks
                    || item.reload_ticks != weapon.reload_ticks
                {
                    return Err(BackendError::ContentValidation(format!(
                        "world weapon '{}' stats (dmg={}, range={}, cd={}, reload={}) diverge from backend '{}' (dmg={}, range={}, cd={}, reload={})",
                        weapon.id,
                        weapon.damage_hp,
                        weapon.range_cm,
                        weapon.cooldown_ticks,
                        weapon.reload_ticks,
                        item.id,
                        item.attack_bonus,
                        item.range_cm,
                        item.cooldown_ticks,
                        item.reload_ticks
                    )));
                }
                world_weapons_verified += 1;
            }
        }

        // 4. Every non-placeholder backend weapon must define complete ranged/combat tuning.
        for item in self.items.values() {
            if item.category == ItemCategory::Weapon && !item.placeholder_visual {
                if item.attack_bonus <= 0
                    || item.range_cm == 0
                    || item.cooldown_ticks == 0
                    || item.reload_ticks == 0
                {
                    return Err(BackendError::ContentValidation(format!(
                        "non-placeholder weapon '{}' must specify positive attack_bonus, range_cm, cooldown_ticks, and reload_ticks",
                        item.id
                    )));
                }
            }
        }

        // 5. Chronicles quests against the world map (ADR-0067).
        let chronicle_problems = self.chronicle_world_problems(&region_entries)?;
        if !chronicle_problems.is_empty() {
            return Err(BackendError::ContentValidation(format!(
                "chronicles do not match the world ({} problems): {}",
                chronicle_problems.len(),
                chronicle_problems.join("; ")
            )));
        }

        // 6. Optional assets/registry.json visual_asset_id cross-check.
        let asset_refs_verified = match assets_registry_json {
            Some(raw) => self.validate_against_asset_registry(raw)?,
            None => 0,
        };

        Ok(WorldCrossValidationReport {
            regions_verified: world_regions.len(),
            world_species_verified,
            world_weapons_verified,
            asset_refs_verified,
            chronicle_quests_verified: self.quests.len(),
        })
    }
}

fn verify_world_species(
    creatures_by_key: &BTreeMap<String, &super::CreatureDef>,
    species_regions: &mut BTreeMap<String, BTreeSet<String>>,
    region_id: &str,
    species_id: &str,
) -> BackendResult<()> {
    let key = canonical_id_key(species_id);
    if !creatures_by_key.contains_key(&key) {
        return Err(BackendError::ContentValidation(format!(
            "world species '{species_id}' in region '{region_id}' has no backend creature/loot entry (canonical key '{key}')"
        )));
    }
    species_regions
        .entry(key)
        .or_default()
        .insert(region_id.to_owned());
    Ok(())
}
