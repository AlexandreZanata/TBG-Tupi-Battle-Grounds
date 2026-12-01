//! In-process 20-region x 50-player capacity and economy benchmark coordinator (`BE023`, `C024`).

mod simulation;
mod workload;

use std::collections::BTreeMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::accounts::AuthConfig;
use crate::content::BackendCatalog;
use crate::engine::BackendEngine;
use crate::error::BackendResult;
use crate::ids::{CharacterId, SeededRng, Uuid128};
use crate::observability::percentile_u64;

use simulation::{seed_benchmark_regions, step_regions_with_aoi};
use workload::{WorkloadState, execute_tick_workload};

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
pub(super) struct SimActor {
    pub(super) character_id: CharacterId,
    pub(super) x_cm: i32,
    pub(super) z_cm: i32,
    pub(super) vx_cm: i32,
    pub(super) vz_cm: i32,
}

#[derive(Debug, Clone)]
pub(super) struct SimRegion {
    pub(super) region_run_id: Uuid128,
    pub(super) actors: Vec<SimActor>,
    pub(super) spawn_ordinal: u64,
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
    let mut op_seq: u128 = 10_000;
    let (mut regions, actor_ids) = seed_benchmark_regions(&mut engine, &cfg, &mut op_seq)?;

    let mut tick_samples_us = Vec::with_capacity(cfg.simulation_ticks);
    let mut delayed_ticks_over_50ms = 0u64;
    let mut aoi_unique_cells_projected = 0u64;
    let mut aoi_player_views_served = 0u64;
    let mut workload = WorkloadState::new(op_seq);

    for tick in 0..cfg.simulation_ticks {
        let now_ms = 2_000 + (tick as u64) * 50;
        let t0 = Instant::now();

        let (cells, views) =
            step_regions_with_aoi(&mut engine, &mut regions, cfg.aoi_cell_size_cm, tick);
        aoi_unique_cells_projected += cells;
        aoi_player_views_served += views;

        execute_tick_workload(
            &mut engine,
            &mut regions,
            &actor_ids,
            &cfg,
            &mut rng,
            &mut workload,
            tick,
            now_ms,
        )?;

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
        economic_tx_count: workload
            .categories
            .values()
            .map(|stats| stats.succeeded)
            .sum(),
        economic_tx_us_p50: percentile_u64(&workload.econ_samples_us, 50),
        economic_tx_us_p95: percentile_u64(&workload.econ_samples_us, 95),
        economic_tx_us_p99: percentile_u64(&workload.econ_samples_us, 99),
        ledger_transactions: recon.ledger.transaction_count,
        total_circulating_tokens: recon.ledger.total_circulating,
        total_fee_sink: recon.ledger.total_fee_sink,
        economy_reconciled: true,
        categories: workload.categories,
        read_ops: workload.read_ops,
    })
}
