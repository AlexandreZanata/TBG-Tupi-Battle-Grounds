//! 20-region x 50-player (1,000 active player) shared-pool simulation & AOI projection reuse harness (`BE026`).

use std::collections::BTreeMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::accounts::{AccountRole, AuthConfig};
use crate::content::BackendCatalog;
use crate::engine::BackendEngine;
use crate::error::BackendResult;
use crate::ids::{CharacterId, SeededRng, Uuid128};
use crate::loot::{KillPosition, KillRewardKey};
use crate::marketplace::MarketSearchQuery;
use crate::observability::percentile_u64;

/// Configuration for the local multi-region single-VPS capacity benchmark.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CapacityBenchConfig {
    pub region_count: usize,
    pub players_per_region: usize,
    pub simulation_ticks: usize,
    pub aoi_cell_size_cm: i32,
}

impl CapacityBenchConfig {
    /// Reference target: 20 regions x 50 players = 1,000 concurrently active players.
    pub const fn target_1000_ccu() -> Self {
        Self {
            region_count: 20,
            players_per_region: 50,
            simulation_ticks: 100, // 5 seconds at 20 Hz
            aoi_cell_size_cm: 800,
        }
    }
}

/// Measured results from running the multi-region benchmark.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapacityBenchReport {
    pub total_players: usize,
    pub region_count: usize,
    pub simulation_ticks: usize,
    pub tick_duration_us_p50: u64,
    pub tick_duration_us_p95: u64,
    pub tick_duration_us_p99: u64,
    pub tick_duration_us_max: u64,
    pub delayed_ticks_over_50ms: u64,
    pub aoi_unique_cells_projected: u64,
    pub aoi_player_views_served: u64,
    pub economic_tx_count: u64,
    pub economic_tx_us_p50: u64,
    pub economic_tx_us_p95: u64,
    pub economic_tx_us_p99: u64,
    pub ledger_transactions: usize,
    pub total_circulating_tokens: i64,
    pub total_fee_sink: i64,
    pub economy_reconciled: bool,
    /// Attempts, successes and failures per workload category: every engine
    /// call is counted, none is silently dropped (audit).
    pub categories: BTreeMap<String, CategoryStats>,
    /// Read-only marketplace searches (not economic transactions).
    pub read_ops: u64,
}

/// Outcome counts of one workload category.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryStats {
    pub attempted: u64,
    pub succeeded: u64,
    pub failed: u64,
    /// Failure counts by error kind, e.g. `OutOfRange`.
    pub failures: BTreeMap<String, u64>,
}

impl CategoryStats {
    fn record<T>(&mut self, result: &BackendResult<T>) -> bool {
        self.attempted += 1;
        match result {
            Ok(_) => {
                self.succeeded += 1;
                true
            }
            Err(error) => {
                self.failed += 1;
                let kind = format!("{error:?}");
                let kind = kind.split(['(', ' ', '{']).next().unwrap_or("Error");
                *self.failures.entry(kind.to_owned()).or_insert(0) += 1;
                false
            }
        }
    }
}

#[derive(Debug, Clone)]
struct SimActor {
    character_id: CharacterId,
    x_cm: i32,
    z_cm: i32,
    vx_cm: i32,
    vz_cm: i32,
}

#[derive(Debug, Clone)]
struct SimRegion {
    region_run_id: Uuid128,
    actors: Vec<SimActor>,
    spawn_ordinal: u64,
}

/// Runs a real 20-region x 50-player (1,000 active players) workload exercising spatial-grid AOI
/// projection reuse + §42 realistic behavioral mix (45% farm/combat, 20% explore, 15% market,
/// 10% trade, 5% craft, 5% social/quest), then runs full `reconcile_economy()`.
pub fn run_local_capacity_benchmark(
    catalog: BackendCatalog,
    cfg: CapacityBenchConfig,
) -> BackendResult<CapacityBenchReport> {
    let total_players = cfg.region_count * cfg.players_per_region;
    let mut engine = BackendEngine::new(1, catalog, AuthConfig::fast_test(), 1_000);
    let mut rng = SeededRng::new(0x7B61_0000_u64.wrapping_add(0x51a7_9921));
    let mut regions = Vec::with_capacity(cfg.region_count);

    // Real accounts (4 characters each, the account cap) created through the
    // engine; starter goods and tokens are seeded. Region instances alternate
    // between the two content regions.
    let mut actor_ids = Vec::with_capacity(total_players);
    let mut op_seq: u128 = 10_000;
    let mut account = None;
    let catalog_clone = engine.catalog().clone();
    for r in 0..cfg.region_count {
        let region_id = if r % 2 == 0 {
            "capital"
        } else {
            "outer_forest"
        };
        let mut actors = Vec::with_capacity(cfg.players_per_region);
        for p in 0..cfg.players_per_region {
            let n = r * cfg.players_per_region + p;
            if n.is_multiple_of(4) {
                let name = format!("bench_{:04}", n / 4);
                account = Some(engine.accounts.register(
                    &name,
                    None,
                    "BenchPass!1234",
                    AccountRole::Player,
                    &name,
                    1_000,
                )?);
            }
            let owner = account.ok_or_else(|| {
                crate::error::BackendError::InvalidState("bench account missing".into())
            })?;
            let cid = engine.create_character(owner, &format!("Player_{n:04}"), region_id)?;
            let (x_cm, z_cm) = (((p as i32) % 10) * 350, ((p as i32) / 10) * 350);
            if let Some(profile) = engine.characters.get_mut(&cid) {
                profile.x_cm = x_cm;
                profile.z_cm = z_cm;
            }
            if let Some(inv) = engine.inventories.get_mut(&cid) {
                for (item_id, qty) in [
                    ("wood", 20),
                    ("animal_bone", 15),
                    ("toxodon_hide", 10),
                    ("healing_herb", 10),
                    ("plant_fiber", 10),
                ] {
                    op_seq += 1;
                    inv.deliver_reward_item(
                        &catalog_clone,
                        &mut engine.items,
                        item_id,
                        qty,
                        Uuid128::from_u128(op_seq),
                        "bench_seed",
                        1_000,
                    )?;
                }
            }
            op_seq += 1;
            engine.ledger.credit_from_mint(
                cid,
                250,
                Uuid128::from_u128(op_seq),
                "bench_seed",
                1_000,
            )?;

            let vx = if p % 2 == 0 { 25 } else { -25 };
            let vz = if p % 3 == 0 { 20 } else { -15 };
            actors.push(SimActor {
                character_id: cid,
                x_cm,
                z_cm,
                vx_cm: vx,
                vz_cm: vz,
            });
            actor_ids.push(cid);
        }
        regions.push(SimRegion {
            region_run_id: Uuid128::from_u128(100 + r as u128),
            actors,
            spawn_ordinal: 1,
        });
    }

    let mut tick_samples_us = Vec::with_capacity(cfg.simulation_ticks);
    let mut econ_samples_us = Vec::new();
    let mut delayed_ticks_over_50ms = 0u64;
    let mut aoi_unique_cells_projected = 0u64;
    let mut aoi_player_views_served = 0u64;
    let mut active_listing_ids = Vec::new();
    let mut categories: BTreeMap<String, CategoryStats> = BTreeMap::new();
    let mut read_ops = 0u64;
    let mut farm_cursor = 0usize;
    let mut ability_cursor = 0usize;

    for tick in 0..cfg.simulation_ticks {
        let now_ms = 2_000 + (tick as u64) * 50;
        let t0 = Instant::now();

        // 1. Step all 20 regions on shared loop: movement + spatial-grid AOI projection reuse!
        for region in &mut regions {
            let mut spatial_grid: BTreeMap<(i32, i32), Vec<(CharacterId, i32, i32)>> =
                BTreeMap::new();
            for actor in &mut region.actors {
                actor.x_cm = (actor.x_cm + actor.vx_cm).clamp(-4_000, 4_000);
                actor.z_cm = (actor.z_cm + actor.vz_cm).clamp(-4_000, 4_000);
                // The engine sees the same positions (trades check proximity).
                if let Some(profile) = engine.characters.get_mut(&actor.character_id) {
                    profile.x_cm = actor.x_cm;
                    profile.z_cm = actor.z_cm;
                }
                let cell = (
                    actor.x_cm.div_euclid(cfg.aoi_cell_size_cm),
                    actor.z_cm.div_euclid(cfg.aoi_cell_size_cm),
                );
                spatial_grid.entry(cell).or_default().push((
                    actor.character_id,
                    actor.x_cm,
                    actor.z_cm,
                ));
            }
            // Project AOI once per occupied cell (at 10 Hz every 2 ticks) and share across cell residents!
            if tick % 2 == 0 {
                for (&(cx, cz), residents) in &spatial_grid {
                    let mut nearby_count = 0usize;
                    for dx in -1..=1 {
                        for dz in -1..=1 {
                            if let Some(bucket) = spatial_grid.get(&(cx + dx, cz + dz)) {
                                nearby_count += bucket.len();
                            }
                        }
                    }
                    aoi_unique_cells_projected += 1;
                    // Reuse one neighborhood projection for every resident inside this cell!
                    if nearby_count > 0 {
                        aoi_player_views_served += residents.len() as u64;
                    }
                }
            }
        }

        // 2. Execute realistic §42 behavioral economic workload each tick across the 1,000 players.
        let batch_base = (tick * 20) % total_players;
        for offset in 0..20 {
            let idx = (batch_base + offset) % total_players;
            let cid = actor_ids[idx];
            let bucket = idx % 100;
            op_seq += 1;
            let op_id = Uuid128::from_u128(op_seq);
            let e0 = Instant::now();

            let r_idx = idx / cfg.players_per_region;
            if bucket < 45 {
                // 45% Farming & combat loot settlement inside outer_forest within kill reward range
                let forest_regions = (cfg.region_count / 2).max(1);
                let forest_r = ((farm_cursor / cfg.players_per_region) % forest_regions) * 2 + 1;
                let forest_r = forest_r.min(cfg.region_count - 1);
                let forest_p = farm_cursor % cfg.players_per_region;
                farm_cursor += 1;
                let reg = &mut regions[forest_r];
                let hunter = &reg.actors[forest_p];
                let hunter_cid = hunter.character_id;
                let kill_pos = KillPosition::new("outer_forest", hunter.x_cm + 150, hunter.z_cm);
                let key = KillRewardKey {
                    world_id: 1,
                    region_run_id: reg.region_run_id,
                    spawn_ordinal: reg.spawn_ordinal,
                };
                reg.spawn_ordinal += 1;
                let result = engine.settle_creature_kill_reward(
                    hunter_cid, "capybara", &kill_pos, key, &mut rng, op_id, now_ms,
                );
                categories.entry("farm".into()).or_default().record(&result);
            } else if bucket < 65 {
                // 20% Exploration: movement is simulated above; not an engine call.
                continue;
            } else if bucket < 80 {
                // 15% Global marketplace list / paginated search / purchase
                if offset % 3 == 0 {
                    let result =
                        engine.market_list_stack(cid, "wood", 2, 20, 600_000, op_id, now_ms);
                    if let Ok(lid) = &result {
                        active_listing_ids.push((*lid, cid));
                    }
                    categories
                        .entry("market_list".into())
                        .or_default()
                        .record(&result);
                } else if offset % 3 == 1 {
                    let _page = engine.market_search(
                        &MarketSearchQuery {
                            item_id: Some("wood".into()),
                            limit: 20,
                            ..Default::default()
                        },
                        now_ms,
                    )?;
                    // Reads are counted apart and kept out of transaction latency.
                    read_ops += 1;
                    continue;
                } else {
                    let Some(position) = active_listing_ids
                        .iter()
                        .rposition(|(_, seller)| *seller != cid)
                    else {
                        // Nothing listed by someone else yet: no attempt.
                        continue;
                    };
                    let (lid, _) = active_listing_ids.remove(position);
                    let result = engine.market_buy(cid, lid, op_id, now_ms);
                    categories
                        .entry("market_buy".into())
                        .or_default()
                        .record(&result);
                }
            } else if bucket < 90 {
                // 10% Direct trade with the nearest player in the same region.
                let Some(peer) = nearest_peer(&regions[r_idx], cid, TRADE_RADIUS_CM) else {
                    continue;
                };
                op_seq += 7;
                let result = trade_round(&mut engine, cid, peer, op_seq, now_ms);
                categories
                    .entry("trade".into())
                    .or_default()
                    .record(&result);
            } else if bucket < 95 {
                // 5% Atomic crafting (workbench recipe when near capital_workbench, field recipe elsewhere)
                let recipe_id = if engine
                    .nearby_crafting_stations(cid)?
                    .contains(&"capital_workbench")
                {
                    "frontier_weapon_recipe"
                } else {
                    "healing_herb_bundle"
                };
                let result = engine.craft_recipe(cid, recipe_id, None, op_id, now_ms);
                categories
                    .entry("craft".into())
                    .or_default()
                    .record(&result);
            } else {
                // 5% Consumable ability: characters rotate so each is off cooldown.
                let user = actor_ids[ability_cursor % total_players];
                ability_cursor += 1;
                let result = engine.activate_ability(user, "field_herb_mend", None, op_id, now_ms);
                categories
                    .entry("ability".into())
                    .or_default()
                    .record(&result);
            }
            econ_samples_us.push(e0.elapsed().as_micros() as u64);
        }

        let tick_us = t0.elapsed().as_micros() as u64;
        if tick_us > 50_000 {
            delayed_ticks_over_50ms += 1;
        }
        tick_samples_us.push(tick_us);
    }

    let recon = engine.reconcile_economy()?;
    Ok(CapacityBenchReport {
        total_players,
        region_count: cfg.region_count,
        simulation_ticks: cfg.simulation_ticks,
        tick_duration_us_p50: percentile_u64(&tick_samples_us, 50),
        tick_duration_us_p95: percentile_u64(&tick_samples_us, 95),
        tick_duration_us_p99: percentile_u64(&tick_samples_us, 99),
        tick_duration_us_max: tick_samples_us.iter().copied().max().unwrap_or(0),
        delayed_ticks_over_50ms,
        aoi_unique_cells_projected,
        aoi_player_views_served,
        // Committed state-changing operations only (searches are read_ops).
        economic_tx_count: categories.values().map(|stats| stats.succeeded).sum(),
        economic_tx_us_p50: percentile_u64(&econ_samples_us, 50),
        economic_tx_us_p95: percentile_u64(&econ_samples_us, 95),
        economic_tx_us_p99: percentile_u64(&econ_samples_us, 99),
        ledger_transactions: recon.ledger.transaction_count,
        total_circulating_tokens: recon.ledger.total_circulating,
        total_fee_sink: recon.ledger.total_fee_sink,
        economy_reconciled: true,
        categories,
        read_ops,
    })
}

const TRADE_RADIUS_CM: i32 = 800;

/// The closest other player of the region within `radius_cm`.
fn nearest_peer(region: &SimRegion, cid: CharacterId, radius_cm: i32) -> Option<CharacterId> {
    let me = region
        .actors
        .iter()
        .find(|actor| actor.character_id == cid)?;
    region
        .actors
        .iter()
        .filter(|other| other.character_id != cid)
        .map(|other| {
            let dx = i64::from(other.x_cm - me.x_cm);
            let dz = i64::from(other.z_cm - me.z_cm);
            (dx * dx + dz * dz, other.character_id)
        })
        .filter(|(distance_sq, _)| *distance_sq <= i64::from(radius_cm).pow(2))
        .min()
        .map(|(_, id)| id)
}

/// One full trade: request, accept, 5 tokens, both lock and confirm.
fn trade_round(
    engine: &mut BackendEngine,
    cid: CharacterId,
    peer: CharacterId,
    op_seq: u128,
    now_ms: u64,
) -> BackendResult<crate::trade::TradeState> {
    let tid = engine.trade_request(cid, peer, Uuid128::from_u128(op_seq - 6), now_ms)?;
    engine.trade_accept(tid, peer, Uuid128::from_u128(op_seq - 5), now_ms)?;
    let rev = engine.trade_set_tokens(tid, cid, 5, Uuid128::from_u128(op_seq - 4), now_ms)?;
    engine.trade_lock(tid, cid, Uuid128::from_u128(op_seq - 3), now_ms)?;
    engine.trade_lock(tid, peer, Uuid128::from_u128(op_seq - 2), now_ms)?;
    engine.trade_confirm(tid, cid, rev, Uuid128::from_u128(op_seq - 1), now_ms)?;
    engine.trade_confirm(tid, peer, rev, Uuid128::from_u128(op_seq), now_ms)
}
