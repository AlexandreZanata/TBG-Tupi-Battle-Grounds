//! Versioned species chances around the canonical backend's weighted loot tables.
use super::Spawn;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path, sync::Arc};
use tbg_world_backend::{content::BackendCatalog, ids::SeededRng, loot::roll_loot_table};
use tbg_world_core::DefeatEvent;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rules {
    pub lifetime_seconds: i32,
    pub pickup_radius_cm: i32,
    pub max_active_per_region: i64,
    rarity: BTreeMap<String, u8>,
    chance_percent: BTreeMap<String, u32>,
}
pub(crate) struct Hunting {
    pub catalog: Arc<BackendCatalog>,
    pub rules: Rules,
}
impl Hunting {
    pub fn load(root: &Path) -> Option<Self> {
        let catalog = BackendCatalog::load_from_dir(&root.join("backend")).ok()?;
        let rules: Rules =
            serde_json::from_slice(&std::fs::read(root.join("ground-loot.json")).ok()?).ok()?;
        if !(1..=600).contains(&rules.lifetime_seconds)
            || !(1..=500).contains(&rules.pickup_radius_cm)
            || !(1..=512).contains(&rules.max_active_per_region)
            || rules.chance_percent.values().any(|v| *v > 100)
            || rules
                .rarity
                .iter()
                .any(|(k, v)| *v > 3 || !catalog.items.contains_key(k))
            || catalog
                .creatures
                .keys()
                .any(|id| !rules.chance_percent.contains_key(id))
        {
            return None;
        }
        Some(Self {
            catalog: Arc::new(catalog),
            rules,
        })
    }
    pub fn rarity(&self, item: &str) -> i16 {
        i16::from(self.rules.rarity.get(item).copied().unwrap_or(0))
    }

    pub fn roll(&self, event: &DefeatEvent) -> Vec<Spawn> {
        let id = event.species.replace('-', "_");
        let table = if id == "forest_creature" {
            "forest_rare_independent"
        } else if let Some(creature) = self.catalog.creatures.get(&id) {
            &creature.loot_table_id
        } else {
            return Vec::new();
        };
        let mut digest = Sha256::new();
        digest.update(b"TBG-ground-loot-v1");
        digest.update(event.lifetime.region_run.get().to_be_bytes());
        digest.update(event.lifetime.ordinal.get().to_be_bytes());
        let seed: [u8; 32] = digest.finalize().into();
        let mut rng = SeededRng::new(u64::from_le_bytes(seed[..8].try_into().unwrap_or_default()));
        if rng.range_u32(1, 100) > self.rules.chance_percent.get(&id).copied().unwrap_or(0) {
            return Vec::new();
        }
        let items = roll_loot_table(&self.catalog, table, &mut rng).unwrap_or_default();
        items
            .into_iter()
            .enumerate()
            .map(|(index, s)| Spawn {
                born: std::time::SystemTime::now(),
                run: crate::persistence::uuid_text(event.lifetime.region_run.get()),
                ordinal: event.lifetime.ordinal.get() as i64,
                part: index as i16,
                region: event.lease.entity().region.get() as i64,
                x: event.position.x_cm,
                z: event.position.z_cm,
                quantity: s.qty as i32,
                rarity: self.rarity(&s.item_id),
                item: s.item_id,
            })
            .collect()
    }
}
