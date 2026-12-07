//! Versioned species chances around the canonical backend's weighted loot tables.
use super::Spawn;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};
use tbg_world_backend::{content::BackendCatalog, ids::SeededRng, loot::roll_loot_table_at_level};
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
/// First part number of guaranteed quest drops; loot tables use the parts below it.
const QUEST_DROP_PART: i16 = 64;
pub(crate) struct Hunting {
    pub catalog: BackendCatalog,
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
        Some(Self { catalog, rules })
    }
    /// ADR-0067 C-O05: one unit of a quest objective item left by `owner`'s kill, picked up by
    /// that explorer only. Its part numbers sit above the loot table's, so a replayed round
    /// never duplicates it.
    pub fn quest_drop(
        &self,
        event: &DefeatEvent,
        item: &str,
        index: i16,
        owner: i64,
    ) -> Option<Spawn> {
        if !self.catalog.items.contains_key(item) {
            return None;
        }
        Some(Spawn {
            born: std::time::SystemTime::now(),
            run: crate::persistence::uuid_text(event.lifetime.region_run.get()),
            ordinal: event.lifetime.ordinal.get() as i64,
            part: QUEST_DROP_PART.saturating_add(index),
            region: event.lease.entity().region.get() as i64,
            x: event.position.x_cm,
            z: event.position.z_cm,
            item: item.to_string(),
            quantity: 1,
            rarity: i16::from(self.rules.rarity.get(item).copied().unwrap_or(0)),
            reserved_for: Some(owner),
        })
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
        // ADR-0035: the individual's level scales the species' chance of any drop, capped.
        let base = self.rules.chance_percent.get(&id).copied().unwrap_or(0);
        let chance =
            tbg_world_core::genetics::drop_chance_percent(base, event.drop_bps, event.drop_ceiling);
        if rng.range_u32(1, 100) > chance {
            return Vec::new();
        }
        let items = roll_loot_table_at_level(&self.catalog, table, event.level, &mut rng)
            .unwrap_or_default();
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
                rarity: i16::from(self.rules.rarity.get(&s.item_id).copied().unwrap_or(0)),
                item: s.item_id,
                reserved_for: None,
            })
            .collect()
    }
}
