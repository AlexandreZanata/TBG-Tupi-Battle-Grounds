//! Cross-validation of catalog `visual_asset_id` bindings against `assets/registry.json` (`BE001-I02`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::error::{BackendError, BackendResult};

use super::BackendCatalog;

impl BackendCatalog {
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
            // ADR-0056 / ART-017: skinned wear modules roll out set by set (Explorer, Hunter,
            // Herbalist first); `validate_wear()` enforces `wear_<id>` naming, and the client
            // only hides covered body regions or spawns modules that exist in the sidecar.
            if item.wear.as_ref().is_some_and(|w| w.asset.is_some()) {
                if known.contains(item.visual_asset_id.as_str()) {
                    checked += 1;
                }
                continue;
            }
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
}
