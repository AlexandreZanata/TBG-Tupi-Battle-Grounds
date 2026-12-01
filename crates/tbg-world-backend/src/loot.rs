//! Configurable deterministic loot tables and idempotent kill reward tracking (`BE009`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{BackendCatalog, ItemQty, LootEntryDef, LootMode};
use crate::error::{BackendError, BackendResult};
use crate::ids::{SeededRng, Uuid128, WorldId};

/// Canonical idempotency key for creature kill rewards (`C016` / `BE009`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KillRewardKey {
    pub world_id: WorldId,
    pub region_run_id: Uuid128,
    pub spawn_ordinal: u64,
}

/// Settled result of one creature defeat, stored for idempotent replay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KillRewardOutcome {
    pub xp_granted: u64,
    pub tokens_granted: i64,
    pub dropped_items: Vec<ItemQty>,
    pub spilled_to_pending: bool,
}

/// Tracks already-settled kill rewards so duplicate death/reward events never double-grant.
#[derive(Debug, Default, Clone)]
pub struct KillRewardLedger {
    settled: BTreeMap<KillRewardKey, KillRewardOutcome>,
}

impl KillRewardLedger {
    pub fn get(&self, key: &KillRewardKey) -> Option<&KillRewardOutcome> {
        self.settled.get(key)
    }

    pub fn record(&mut self, key: KillRewardKey, outcome: KillRewardOutcome) {
        self.settled.insert(key, outcome);
    }
}

/// Rolls a declarative `LootTableDef` deterministically using `SeededRng`.
pub fn roll_loot_table(
    catalog: &BackendCatalog,
    loot_table_id: &str,
    rng: &mut SeededRng,
) -> BackendResult<Vec<ItemQty>> {
    let table = catalog
        .loot_tables
        .get(loot_table_id)
        .ok_or_else(|| BackendError::NotFound(format!("loot table {loot_table_id}")))?;
    let mut drops: Vec<ItemQty> = Vec::new();

    for entry in &table.guaranteed {
        let qty = rng.range_u32(entry.min_qty, entry.max_qty);
        drops.push(ItemQty {
            item_id: entry.item_id.clone(),
            qty,
        });
    }

    if table.entries.is_empty() {
        return Ok(drops);
    }

    match table.mode {
        LootMode::WeightedSingle => {
            if let Some(entry) = pick_weighted(&table.entries, rng) {
                drops.push(ItemQty {
                    item_id: entry.item_id.clone(),
                    qty: rng.range_u32(entry.min_qty, entry.max_qty),
                });
            }
        }
        LootMode::WeightedMulti => {
            for _ in 0..table.rolls.max(1) {
                if let Some(entry) = pick_weighted(&table.entries, rng) {
                    drops.push(ItemQty {
                        item_id: entry.item_id.clone(),
                        qty: rng.range_u32(entry.min_qty, entry.max_qty),
                    });
                }
            }
        }
        LootMode::Independent => {
            for entry in &table.entries {
                let roll = rng.range_u32(1, 100);
                if roll <= entry.weight.min(100) {
                    drops.push(ItemQty {
                        item_id: entry.item_id.clone(),
                        qty: rng.range_u32(entry.min_qty, entry.max_qty),
                    });
                }
            }
        }
    }

    Ok(drops)
}

fn pick_weighted<'a>(entries: &'a [LootEntryDef], rng: &mut SeededRng) -> Option<&'a LootEntryDef> {
    let total_weight: u64 = entries.iter().map(|e| u64::from(e.weight)).sum();
    if total_weight == 0 {
        return None;
    }
    let mut ticket = rng.next_u64() % total_weight;
    for entry in entries {
        let w = u64::from(entry.weight);
        if ticket < w {
            return Some(entry);
        }
        ticket -= w;
    }
    entries.last()
}
