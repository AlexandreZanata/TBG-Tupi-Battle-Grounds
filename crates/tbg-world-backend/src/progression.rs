//! Persistent character progression, server-authoritative level/XP curves, and multi-mount evolution.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, WorldId};

/// Owned mount with Evolution stage tracked strictly on the server (`BE014`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedMount {
    pub mount_id: String,
    pub species_id: String,
    pub evolution_stage: u8,
    pub mount_xp: u64,
}

/// Persistent character profile and progression state (`BE003`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterProfile {
    pub world_id: WorldId,
    pub account_id: AccountId,
    pub character_id: CharacterId,
    pub display_name: String,
    pub region_id: String,
    pub x_cm: i32,
    pub z_cm: i32,
    pub respawn_region_id: String,
    pub xp: u64,
    pub level: u32,
    pub current_hp: i32,
    pub active_mount_id: String,
    pub mounts: BTreeMap<String, OwnedMount>,
}

impl CharacterProfile {
    /// Creates a starter character on level 1 with the starter Forest Raptor mount.
    pub fn new(
        world_id: WorldId,
        account_id: AccountId,
        character_id: CharacterId,
        display_name: String,
        region_id: String,
        catalog: &BackendCatalog,
    ) -> Self {
        let base = catalog.level_for_xp(0);
        let starter_species = catalog
            .progression
            .mounts
            .first()
            .map_or_else(|| "raptor_forest".to_string(), |m| m.species_id.clone());
        let mut mounts = BTreeMap::new();
        mounts.insert(
            starter_species.clone(),
            OwnedMount {
                mount_id: starter_species.clone(),
                species_id: starter_species.clone(),
                evolution_stage: 0,
                mount_xp: 0,
            },
        );
        Self {
            world_id,
            account_id,
            character_id,
            display_name,
            respawn_region_id: region_id.clone(),
            region_id,
            x_cm: 0,
            z_cm: 0,
            xp: 0,
            level: base.level,
            current_hp: base.base_hp,
            active_mount_id: starter_species,
            mounts,
        }
    }

    /// Grants XP to character and active mount, recalculating level and Evolution stage canonically.
    pub fn grant_xp(&mut self, amount: u64, catalog: &BackendCatalog) -> (u32, u8) {
        self.xp = self.xp.saturating_add(amount);
        let row = catalog.level_for_xp(self.xp);
        self.level = row.level;
        if self.current_hp > row.base_hp {
            // Equipment max_hp may exceed base_hp; only raise on level-up floor if needed.
        }
        let mut evo_stage = 0u8;
        if let Some(mount) = self.mounts.get_mut(&self.active_mount_id) {
            mount.mount_xp = mount.mount_xp.saturating_add(amount);
            if let Some(def) = catalog
                .progression
                .mounts
                .iter()
                .find(|m| m.species_id == mount.species_id)
            {
                for (idx, threshold) in def.evolution_xp_thresholds.iter().enumerate() {
                    if mount.mount_xp >= *threshold {
                        mount.evolution_stage = idx as u8;
                    }
                }
            }
            evo_stage = mount.evolution_stage;
        }
        (self.level, evo_stage)
    }

    /// Unlocks an additional mount species when character level meets the catalog requirement.
    pub fn unlock_mount(
        &mut self,
        species_id: &str,
        catalog: &BackendCatalog,
    ) -> BackendResult<()> {
        let def = catalog
            .progression
            .mounts
            .iter()
            .find(|m| m.species_id == species_id)
            .ok_or_else(|| BackendError::NotFound(format!("mount species {species_id}")))?;
        if self.level < def.unlock_level {
            return Err(BackendError::LevelTooLow {
                required: def.unlock_level,
                actual: self.level,
            });
        }
        self.mounts
            .entry(species_id.to_string())
            .or_insert_with(|| OwnedMount {
                mount_id: species_id.to_string(),
                species_id: species_id.to_string(),
                evolution_stage: 0,
                mount_xp: 0,
            });
        Ok(())
    }

    /// Switches active mount to an owned mount.
    pub fn switch_mount(&mut self, mount_id: &str) -> BackendResult<()> {
        if !self.mounts.contains_key(mount_id) {
            return Err(BackendError::NotFound(format!(
                "mount {mount_id} not owned by character {}",
                self.character_id
            )));
        }
        self.active_mount_id = mount_id.to_string();
        Ok(())
    }

    /// Euclidean distance squared in cm^2 for proximity validation.
    pub fn within_radius_cm(&self, x_cm: i32, z_cm: i32, radius_cm: u32) -> bool {
        let dx = i64::from(self.x_cm) - i64::from(x_cm);
        let dz = i64::from(self.z_cm) - i64::from(z_cm);
        let r = i64::from(radius_cm);
        dx * dx + dz * dz <= r * r
    }
}
