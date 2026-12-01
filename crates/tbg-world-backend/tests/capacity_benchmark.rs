//! Local 20-region x 50-player (1,000 active players) single-VPS simulation & economy capacity benchmark (`BE026`).

use std::path::PathBuf;

use tbg_world_backend::capacity::{CapacityBenchConfig, run_local_capacity_benchmark};
use tbg_world_backend::content::BackendCatalog;

#[test]
fn local_1000_player_20_region_capacity_and_economy_benchmark() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let catalog = BackendCatalog::load_from_dir(&root.join("content/backend"))
        .expect("load declarative content catalog");
    let report = run_local_capacity_benchmark(catalog, CapacityBenchConfig::target_1000_ccu())
        .expect("1000-player 20-region benchmark must complete cleanly");

    println!(
        "CAPACITY_BENCH_1000_PLAYERS: {}",
        serde_json::to_string_pretty(&report).unwrap()
    );

    assert_eq!(report.total_players, 1_000);
    assert_eq!(report.region_count, 20);
    assert!(report.economy_reconciled);
    assert_eq!(report.delayed_ticks_over_50ms, 0);
    assert!(report.aoi_player_views_served > report.aoi_unique_cells_projected);
    // Every workload category ran and none failed silently (audit).
    for category in [
        "farm",
        "market_list",
        "market_buy",
        "trade",
        "craft",
        "ability",
    ] {
        let stats = &report.categories[category];
        assert!(stats.attempted > 0, "{category} was exercised");
        assert_eq!(stats.failed, 0, "{category} failures: {:?}", stats.failures);
    }
    assert!(report.economic_tx_count >= 1_400);
    assert!(report.tick_duration_us_p95 < 20_000); // Proposed SLO: p95 < 20 ms
}
