//! Shared catalog, snapshot, and dual-slot rolling deploy fixtures for `distributed_fixes`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::rolling_deploy::{
    HostHeadroom, RegionOwnershipState, ReleaseCompatibility, RollingDeployController, WorkerSlot,
};
use tbg_world_backend::snapshots::{REGION_SNAPSHOT_SCHEMA_VERSION, RegionSnapshot};

pub(crate) fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/backend")
        .canonicalize()
        .expect("content/backend exists")
}

pub(crate) fn load_catalog() -> BackendCatalog {
    BackendCatalog::load_from_dir(&content_dir()).expect("backend catalog loads")
}

// ---------------------------------------------------------------- gateway

pub(crate) fn headroom() -> HostHeadroom {
    HostHeadroom {
        free_ram_mib: 8_192,
        free_disk_gib: 50,
        cpu_utilization_pct: 30,
    }
}

pub(crate) fn deploy_with_two_regions() -> (RollingDeployController, Uuid128) {
    let mut ctl = RollingDeployController::default();
    ctl.register_region("capital", WorkerSlot::A, 0);
    ctl.register_region("outer-forest", WorkerSlot::A, 0);
    let dep = ctl
        .begin_rolling_deploy(
            WorkerSlot::A,
            ReleaseCompatibility::CompatibleRolling,
            headroom(),
            10,
        )
        .unwrap();
    (ctl, dep)
}

pub(crate) fn snapshot(region_id: &str, owner_generation: u64) -> RegionSnapshot {
    RegionSnapshot {
        schema_version: REGION_SNAPSHOT_SCHEMA_VERSION,
        region_id: region_id.into(),
        region_run_id: Uuid128::from_u128(1),
        owner_generation,
        tick_number: 9,
        content_revision: 1,
        rng_state: 42,
        characters: vec![],
        creatures: vec![],
        spawn_timers_ms: BTreeMap::new(),
        mini_boss_counters: BTreeMap::new(),
        active_event_occurrences: vec![],
        pending_transfers: vec![],
        captured_at_ms: 20,
    }
}

pub(crate) fn owner(
    ctl: &RollingDeployController,
    region: &str,
) -> (WorkerSlot, u64, RegionOwnershipState) {
    let row = &ctl.ownership[region];
    (row.owner_slot, row.owner_generation, row.state)
}

pub(crate) fn revision(base: &BackendCatalog, rev: u32) -> BackendCatalog {
    let mut c = base.clone();
    c.revision = rev;
    c
}

pub(crate) fn copy_bundle_with_revision(rev: u32) -> PathBuf {
    let dst = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "distributed-fixes-bundle-{}-{rev}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dst);
    copy_dir(&content_dir(), &dst);
    let path = dst.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["revision"] = serde_json::json!(rev);
    fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    dst
}

pub(crate) fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let target = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub(crate) fn set_stock(catalog: &mut BackendCatalog, item: &str, stock: Option<u32>) {
    let shop = catalog.shops.get_mut("frontier_trader").unwrap();
    shop.offers
        .iter_mut()
        .find(|o| o.item_id == item)
        .unwrap()
        .initial_stock = stock;
}
