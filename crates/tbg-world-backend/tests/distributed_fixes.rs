//! Regression tests for distributed-correctness fixes: gateway handoff ordering, deploy fencing and
//! recovery, live-content revisions, territory PvP windows, NPC stock resync, and snapshot sealing.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use tbg_world_backend::content::{BackendCatalog, QuestObjectiveDef, QuestObjectiveKind};
use tbg_world_backend::error::BackendError;
use tbg_world_backend::gateway::GatewayRouter;
use tbg_world_backend::ids::{Uuid128, sha256_bytes};
use tbg_world_backend::live_content::{
    ContentRevisionStatus, LiveContentManager, catalog_content_digest,
};
use tbg_world_backend::npc_shop::NpcShopState;
use tbg_world_backend::protocol::DOMAIN_PROTOCOL_VERSION;
use tbg_world_backend::rolling_deploy::{
    DeploymentPhase, HostHeadroom, RegionOwnershipState, ReleaseCompatibility,
    RollingDeployController, WorkerSlot,
};
use tbg_world_backend::snapshots::{REGION_SNAPSHOT_SCHEMA_VERSION, RegionSnapshot};
use tbg_world_backend::territories::TerritoryStore;

fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/backend")
        .canonicalize()
        .expect("content/backend exists")
}

fn load_catalog() -> BackendCatalog {
    BackendCatalog::load_from_dir(&content_dir()).expect("backend catalog loads")
}

// ---------------------------------------------------------------- gateway

fn route(gw: &mut GatewayRouter, account: u64, payload: u8, now_ms: u64) -> bool {
    gw.route_client_frame(
        "10.0.0.1",
        DOMAIN_PROTOCOL_VERSION,
        "outer_forest",
        account,
        1,
        vec![payload],
        now_ms,
    )
    .expect("frame accepted")
    .is_some()
}

#[test]
fn gateway_handoff_release_keeps_order_and_relabels_to_new_owner() {
    let mut gw = GatewayRouter::new();
    gw.update_route("outer_forest", WorkerSlot::A, 1, false)
        .unwrap();
    gw.update_route("outer_forest", WorkerSlot::A, 1, true)
        .unwrap();
    assert!(!route(&mut gw, 7, 1, 100));
    assert!(!route(&mut gw, 8, 2, 110));

    // Flushing while buffering is on would deliver to the old owner: refused.
    assert!(matches!(
        gw.flush_handoff_buffer("outer_forest"),
        Err(BackendError::InvalidState(_))
    ));

    // Ending buffering hands back the held frames, oldest first, for the new owner (B, gen 2).
    let released = gw
        .update_route("outer_forest", WorkerSlot::B, 2, false)
        .unwrap();
    let order: Vec<_> = released
        .iter()
        .map(|(slot, f)| (*slot, f.owner_generation, f.payload[0]))
        .collect();
    assert_eq!(order, vec![(WorkerSlot::B, 2, 1), (WorkerSlot::B, 2, 2)]);
    assert_eq!(gw.buffered_len("outer_forest"), 0);

    // A newer frame goes straight through and can no longer overtake anything held.
    let (slot, frame) = gw
        .route_client_frame(
            "10.0.0.1",
            DOMAIN_PROTOCOL_VERSION,
            "outer_forest",
            7,
            1,
            vec![3],
            120,
        )
        .unwrap()
        .expect("routed directly");
    assert_eq!((slot, frame.owner_generation), (WorkerSlot::B, 2));
    assert!(gw.flush_handoff_buffer("outer_forest").unwrap().is_empty());
}

#[test]
fn gateway_rejects_same_generation_for_a_different_slot() {
    let mut gw = GatewayRouter::new();
    gw.update_route("capital", WorkerSlot::A, 3, false).unwrap();
    assert!(matches!(
        gw.update_route("capital", WorkerSlot::B, 3, false),
        Err(BackendError::StaleOwnerGeneration {
            expected: 4,
            provided: 3
        })
    ));
    assert!(gw.update_route("capital", WorkerSlot::A, 2, false).is_err());
    // Same slot and generation may toggle buffering; a newer generation may move slots.
    gw.update_route("capital", WorkerSlot::A, 3, true).unwrap();
    gw.update_route("capital", WorkerSlot::B, 4, false).unwrap();
    assert_eq!(gw.route("capital").unwrap().slot, WorkerSlot::B);
}

#[test]
fn gateway_stalled_handoff_drops_frames_and_rejects_until_route_updates() {
    let mut gw = GatewayRouter::new();
    gw.update_route("outer_forest", WorkerSlot::A, 1, true)
        .unwrap();
    assert!(!route(&mut gw, 7, 1, 1_000));
    let budget = gw.max_handoff_buffer_ms;
    let err = gw
        .route_client_frame(
            "10.0.0.1",
            DOMAIN_PROTOCOL_VERSION,
            "outer_forest",
            7,
            1,
            vec![2],
            1_000 + budget,
        )
        .expect_err("stalled handoff rejects new frames");
    assert!(matches!(err, BackendError::RateLimited(_)));
    assert_eq!(gw.buffered_len("outer_forest"), 0);
    // The late controller ends buffering: nothing stale is delivered.
    assert!(
        gw.update_route("outer_forest", WorkerSlot::B, 2, false)
            .unwrap()
            .is_empty()
    );
    assert!(route(&mut gw, 7, 3, 1_000 + budget + 10));
}

#[test]
fn gateway_handoff_buffer_caps_each_client_share() {
    let mut gw = GatewayRouter::new();
    gw.update_route("outer_forest", WorkerSlot::A, 1, true)
        .unwrap();
    let share = gw.max_buffered_per_client;
    for i in 0..share {
        assert!(!route(&mut gw, 7, i as u8, 100));
    }
    let err = gw
        .route_client_frame(
            "10.0.0.1",
            DOMAIN_PROTOCOL_VERSION,
            "outer_forest",
            7,
            1,
            vec![0],
            100,
        )
        .expect_err("client share exhausted");
    assert!(matches!(err, BackendError::RateLimited(_)));
    assert!(!route(&mut gw, 8, 0, 100));
    assert_eq!(gw.buffered_len("outer_forest"), share + 1);
}

#[test]
fn gateway_prunes_expired_ip_windows_and_caps_tracked_addresses() {
    let mut gw = GatewayRouter::new();
    gw.update_route("capital", WorkerSlot::A, 1, false).unwrap();
    let send = |gw: &mut GatewayRouter, ip: &str, now_ms: u64| {
        gw.route_client_frame(ip, DOMAIN_PROTOCOL_VERSION, "capital", 1, 1, vec![], now_ms)
    };
    for i in 0..50 {
        send(&mut gw, &format!("10.0.1.{i}"), 1_000).unwrap();
    }
    assert_eq!(gw.tracked_ip_count(), 50);
    let next_window = 1_000 + gw.ip_window_ms;
    send(&mut gw, "10.0.2.1", next_window).unwrap();
    assert_eq!(gw.tracked_ip_count(), 1);

    gw.max_tracked_ips = 2;
    send(&mut gw, "10.0.2.2", 2_100).unwrap();
    assert!(matches!(
        send(&mut gw, "10.0.2.3", 2_100),
        Err(BackendError::RateLimited(_))
    ));
    // Known addresses keep working while the table is full.
    send(&mut gw, "10.0.2.2", 2_101).unwrap();
}

// ---------------------------------------------------------------- rolling deploy

fn headroom() -> HostHeadroom {
    HostHeadroom {
        free_ram_mib: 8_192,
        free_disk_gib: 50,
        cpu_utilization_pct: 30,
    }
}

fn deploy_with_two_regions() -> (RollingDeployController, Uuid128) {
    let mut ctl = RollingDeployController::default();
    ctl.register_region("capital", WorkerSlot::A, 0);
    ctl.register_region("outer_forest", WorkerSlot::A, 0);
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

fn snapshot(region_id: &str, owner_generation: u64) -> RegionSnapshot {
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

fn owner(ctl: &RollingDeployController, region: &str) -> (WorkerSlot, u64, RegionOwnershipState) {
    let row = &ctl.ownership[region];
    (row.owner_slot, row.owner_generation, row.state)
}

#[test]
fn draining_source_is_fenced_against_writes() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    assert!(matches!(
        ctl.verify_owner_generation("capital", WorkerSlot::A, g),
        Err(BackendError::StaleOwnerGeneration { .. })
    ));
    let sealed = snapshot("capital", g).seal().unwrap();
    assert!(ctl.persist_checkpoint(WorkerSlot::A, sealed).is_err());
    assert!(!ctl.checkpoints.contains_key("capital"));
    // The region that is not draining still accepts its owner's writes.
    ctl.verify_owner_generation("outer_forest", WorkerSlot::A, 1)
        .unwrap();
}

#[test]
fn drain_requires_active_deployment_member_region_owned_by_source() {
    let (mut ctl, dep) = deploy_with_two_regions();
    ctl.register_region("late_region", WorkerSlot::A, 15);
    assert!(ctl.start_region_drain(dep, "late_region", 20).is_err());
    assert!(
        ctl.start_region_drain(Uuid128::from_u128(99), "capital", 20)
            .is_err()
    );
    ctl.rollback_region_forward("capital", WorkerSlot::B, 20)
        .unwrap();
    assert!(ctl.start_region_drain(dep, "capital", 21).is_err());
    assert_eq!(owner(&ctl, "capital").2, RegionOwnershipState::Active);
    ctl.start_region_drain(dep, "outer_forest", 22).unwrap();
    assert!(ctl.start_region_drain(dep, "outer_forest", 23).is_err());
}

#[test]
fn recovery_never_undoes_a_committed_cutover_or_a_finished_deployment() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "outer_forest", 20).unwrap();
    ctl.commit_region_handoff(dep, snapshot("outer_forest", g), 30)
        .unwrap();
    let g_cap = ctl.start_region_drain(dep, "capital", 40).unwrap();

    let recovered = ctl.recover_interrupted_deploy(dep, 50).unwrap();
    assert_eq!(recovered.len(), 2);
    assert_eq!(
        owner(&ctl, "outer_forest"),
        (WorkerSlot::B, g + 1, RegionOwnershipState::Active)
    );
    assert_eq!(
        owner(&ctl, "capital"),
        (WorkerSlot::A, g_cap + 1, RegionOwnershipState::Active)
    );
    assert_eq!(ctl.journal[&dep].phase, DeploymentPhase::Aborted);

    // A second recovery of the same (now aborted) deployment changes nothing.
    assert!(ctl.recover_interrupted_deploy(dep, 60).is_err());
    assert_eq!(owner(&ctl, "capital").1, g_cap + 1);

    // A completed deployment is never rewritten, and an old id never clears the active one.
    let mut ctl = RollingDeployController::default();
    ctl.register_region("capital", WorkerSlot::A, 0);
    let first = ctl
        .begin_rolling_deploy(
            WorkerSlot::A,
            ReleaseCompatibility::CompatibleRolling,
            headroom(),
            1,
        )
        .unwrap();
    let g = ctl.start_region_drain(first, "capital", 2).unwrap();
    ctl.commit_region_handoff(first, snapshot("capital", g), 3)
        .unwrap();
    ctl.finish_rolling_deploy(first, 4).unwrap();
    let second = ctl
        .begin_rolling_deploy(
            WorkerSlot::B,
            ReleaseCompatibility::CompatibleRolling,
            headroom(),
            5,
        )
        .unwrap();
    ctl.start_region_drain(second, "capital", 6).unwrap();
    assert!(ctl.recover_interrupted_deploy(first, 7).is_err());
    assert_eq!(ctl.journal[&first].phase, DeploymentPhase::Completed);
    assert_eq!(ctl.active_deployment, Some(second));
    assert_eq!(
        owner(&ctl, "capital"),
        (WorkerSlot::B, g + 1, RegionOwnershipState::Draining)
    );
}

#[test]
fn recovery_skips_a_row_that_moved_after_drain() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    // An operator already moved the region forward; recovery must not move it back.
    let moved = ctl
        .rollback_region_forward("capital", WorkerSlot::B, 25)
        .unwrap();
    assert_eq!(moved, g + 1);
    ctl.recover_interrupted_deploy(dep, 30).unwrap();
    assert_eq!(
        owner(&ctl, "capital"),
        (WorkerSlot::B, g + 1, RegionOwnershipState::Active)
    );
}

#[test]
fn commit_after_abort_is_refused() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    ctl.recover_interrupted_deploy(dep, 30).unwrap();
    let before = owner(&ctl, "capital");
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", g), 40)
            .is_err()
    );
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", g + 1), 40)
            .is_err()
    );
    assert_eq!(owner(&ctl, "capital"), before);
    assert_eq!(before.0, WorkerSlot::A);
}

#[test]
fn commit_requires_a_draining_region() {
    let (mut ctl, dep) = deploy_with_two_regions();
    // Pending (never drained) region cannot be cut over.
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", 1), 20)
            .is_err()
    );
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    ctl.commit_region_handoff(dep, snapshot("capital", g), 30)
        .unwrap();
    // A second commit of the same region is refused (no generation G + 2 from one drain).
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", g + 1), 31)
            .is_err()
    );
    assert_eq!(owner(&ctl, "capital").1, g + 1);
}

#[test]
fn re_registering_a_region_never_reuses_a_generation() {
    let mut ctl = RollingDeployController::default();
    ctl.register_region("capital", WorkerSlot::A, 0);
    ctl.rollback_region_forward("capital", WorkerSlot::B, 1)
        .unwrap();
    ctl.register_region("capital", WorkerSlot::A, 2);
    assert_eq!(owner(&ctl, "capital").1, 3);
}

// ---------------------------------------------------------------- live content

fn revision(base: &BackendCatalog, rev: u32) -> BackendCatalog {
    let mut c = base.clone();
    c.revision = rev;
    c
}

#[test]
fn content_revision_numbers_are_never_reused_after_rollback() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let none = BTreeSet::new();
    let r2 = live
        .stage_candidate(revision(&base, 2), &none, "ops")
        .unwrap();
    live.activate_staged(r2, "ops", 10).unwrap();
    live.rollback_to_revision(1, &none, "ops", 20).unwrap();
    assert!(matches!(
        live.stage_candidate(revision(&base, 2), &none, "ops"),
        Err(BackendError::ContentValidation(_))
    ));
    live.stage_candidate(revision(&base, 3), &none, "ops")
        .unwrap();
    // A staged revision cannot be overwritten either.
    assert!(
        live.stage_candidate(revision(&base, 3), &none, "ops")
            .is_err()
    );
}

#[test]
fn staged_digest_is_recomputed_never_trusted() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let none = BTreeSet::new();
    let mut forged = revision(&base, 2);
    forged.items.get_mut("healing_herb").unwrap().name = "Changed Herb".into();
    forged.bundle_sha256 = base.bundle_sha256;
    let expected = catalog_content_digest(&forged).unwrap();
    live.stage_candidate(forged, &none, "ops").unwrap();
    let rec = live
        .history()
        .into_iter()
        .find(|r| r.revision == 2)
        .unwrap();
    assert_ne!(rec.bundle_sha256, base.bundle_sha256);
    assert_eq!(rec.bundle_sha256, expected);
    assert_eq!(live.get_revision(2).unwrap().bundle_sha256, expected);

    // Bundles staged from disk carry the loader's digest of the manifest bytes.
    let dir = copy_bundle_with_revision(3);
    let r3 = live.stage_bundle_dir(&dir, &none, "ops").unwrap();
    let manifest = fs::read(dir.join("manifest.json")).unwrap();
    let rec = live
        .history()
        .into_iter()
        .find(|r| r.revision == r3)
        .unwrap();
    assert_eq!(rec.bundle_sha256, sha256_bytes(&manifest));
    fs::remove_dir_all(&dir).unwrap();
}

fn copy_bundle_with_revision(rev: u32) -> PathBuf {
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

fn copy_dir(src: &Path, dst: &Path) {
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

#[test]
fn rollback_targets_only_older_previously_active_revisions() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let none = BTreeSet::new();
    live.stage_candidate(revision(&base, 2), &none, "ops")
        .unwrap();
    live.activate_staged(2, "ops", 10).unwrap();
    live.stage_candidate(revision(&base, 3), &none, "ops")
        .unwrap();
    // Staged (never active), the active one itself, and unknown revisions are refused.
    assert!(live.rollback_to_revision(3, &none, "ops", 20).is_err());
    assert!(live.rollback_to_revision(2, &none, "ops", 20).is_err());
    assert!(live.rollback_to_revision(9, &none, "ops", 20).is_err());
    live.rollback_to_revision(1, &none, "ops", 20).unwrap();
    // Revision 2 is newer than the active 1: not a rollback.
    assert!(live.rollback_to_revision(2, &none, "ops", 30).is_err());
    assert_eq!(live.active_revision(), 1);
    let status: BTreeMap<_, _> = live
        .history()
        .into_iter()
        .map(|r| (r.revision, r.status))
        .collect();
    assert_eq!(status[&2], ContentRevisionStatus::RolledBack);
    assert_eq!(status[&3], ContentRevisionStatus::Staged);
}

#[test]
fn pinned_operations_block_activation_and_rollback() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let none = BTreeSet::new();
    live.stage_candidate(revision(&base, 2), &none, "ops")
        .unwrap();
    let pinned = live.pin_active_revision();
    assert!(matches!(
        live.activate_staged(2, "ops", 10),
        Err(BackendError::InvalidState(_))
    ));
    live.release_pin(pinned);
    live.activate_staged(2, "ops", 11).unwrap();
    let pinned = live.pin_active_revision();
    assert!(live.rollback_to_revision(1, &none, "ops", 12).is_err());
    live.release_pin(pinned);
    live.rollback_to_revision(1, &none, "ops", 13).unwrap();
}

// ---------------------------------------------------------------- territories

#[test]
fn contest_window_pvp_ends_with_the_window() {
    let catalog = load_catalog();
    let mut store = TerritoryStore::from_catalog(&catalog);
    store
        .open_contest_window("outer_forest_outpost", true, 10_000)
        .unwrap();
    assert!(store.is_pvp_active_in_region("outer_forest", 9_999));
    assert!(!store.is_pvp_active_in_region("outer_forest", 10_000));
    assert!(!store.is_pvp_active_in_region("capital", 9_999));
    // The window never turns into permanent baseline PvP.
    assert!(!store.is_pvp_enabled_in_region("outer_forest"));
}

#[test]
fn territory_resync_keeps_owners_adds_new_and_drops_removed() {
    let catalog = load_catalog();
    let mut store = TerritoryStore::from_catalog(&catalog);
    let guild = Uuid128::from_u128(77);
    store
        .territories
        .get_mut("outer_forest_outpost")
        .unwrap()
        .owner_guild_id = Some(guild);

    let mut next = revision(&catalog, 2);
    let mut def = next.territories["outer_forest_outpost"].clone();
    next.territories
        .get_mut("outer_forest_outpost")
        .unwrap()
        .pvp_enabled_by_default = true;
    def.id = "capital_gate".into();
    def.region_id = "capital".into();
    next.territories.insert(def.id.clone(), def);
    store.sync_with_catalog(&next, 100);
    let kept = &store.territories["outer_forest_outpost"];
    assert_eq!(kept.owner_guild_id, Some(guild));
    assert!(kept.pvp_enabled);
    assert_eq!(store.territories["capital_gate"].owner_guild_id, None);

    // Rolling back to the original content drops the new territory and restores baseline PvP.
    store.sync_with_catalog(&catalog, 200);
    assert!(!store.territories.contains_key("capital_gate"));
    assert!(!store.territories["outer_forest_outpost"].pvp_enabled);

    let mut removed = revision(&catalog, 3);
    removed.territories.clear();
    store.sync_with_catalog(&removed, 300);
    assert!(store.territories.is_empty());
    let last = store.history.last().unwrap();
    assert_eq!(
        (last.previous_guild_id, last.new_guild_id),
        (Some(guild), None)
    );
}

// ---------------------------------------------------------------- npc shop

fn set_stock(catalog: &mut BackendCatalog, item: &str, stock: Option<u32>) {
    let shop = catalog.shops.get_mut("frontier_trader").unwrap();
    shop.offers
        .iter_mut()
        .find(|o| o.item_id == item)
        .unwrap()
        .initial_stock = stock;
}

#[test]
fn shop_resync_applies_stock_config_and_rollbacks_without_refill() {
    let v1 = load_catalog();
    let mut shops = NpcShopState::from_catalog(&v1);
    assert_eq!(
        shops.remaining_stock("frontier_trader", "stamina_tonic"),
        Some(Some(25))
    );
    shops
        .reserve_stock("frontier_trader", "stamina_tonic", 4)
        .unwrap();

    // Limited -> unlimited, and unlimited -> limited.
    let mut v2 = revision(&v1, 2);
    set_stock(&mut v2, "stamina_tonic", None);
    set_stock(&mut v2, "healing_herb", Some(3));
    shops.sync_with_catalog(&v2);
    assert_eq!(
        shops.remaining_stock("frontier_trader", "stamina_tonic"),
        Some(None)
    );
    assert_eq!(
        shops.remaining_stock("frontier_trader", "healing_herb"),
        Some(Some(3))
    );
    shops
        .reserve_stock("frontier_trader", "stamina_tonic", 100)
        .unwrap();
    shops
        .reserve_stock("frontier_trader", "healing_herb", 3)
        .unwrap();
    assert!(
        shops
            .reserve_stock("frontier_trader", "healing_herb", 1)
            .is_err()
    );

    // Rollback restores the limit, keeping the 4 limited sales (no refill to 25).
    shops.sync_with_catalog(&v1);
    assert_eq!(
        shops.remaining_stock("frontier_trader", "stamina_tonic"),
        Some(Some(21))
    );
    assert_eq!(
        shops.remaining_stock("frontier_trader", "healing_herb"),
        Some(None)
    );

    // A lowered cap never goes negative; a removed offer stops selling.
    let mut v3 = revision(&v1, 3);
    set_stock(&mut v3, "stamina_tonic", Some(2));
    v3.shops
        .get_mut("frontier_trader")
        .unwrap()
        .offers
        .retain(|o| o.item_id != "hunter_cloak");
    shops.sync_with_catalog(&v3);
    assert_eq!(
        shops.remaining_stock("frontier_trader", "stamina_tonic"),
        Some(Some(0))
    );
    assert_eq!(
        shops.remaining_stock("frontier_trader", "hunter_cloak"),
        None
    );
    assert!(matches!(
        shops.reserve_stock("frontier_trader", "hunter_cloak", 1),
        Err(BackendError::NotFound(_))
    ));
}

// ---------------------------------------------------------------- snapshots

#[test]
fn snapshot_unseal_rejects_tamper_schema_header_and_trailing_bytes() {
    let snap = snapshot("outer_forest", 4);
    let sealed = snap.seal().unwrap();
    assert_eq!(RegionSnapshot::unseal(&sealed).unwrap(), snap);

    let mut tampered = sealed.clone();
    let last = tampered.payload_bytes.len() - 1;
    tampered.payload_bytes[last] ^= 0x01;
    assert!(RegionSnapshot::unseal(&tampered).is_err());

    let mut bad_digest = sealed.clone();
    bad_digest.sha256[0] ^= 0xff;
    assert!(RegionSnapshot::unseal(&bad_digest).is_err());

    let mut wrong_schema = sealed.clone();
    wrong_schema.schema_version = REGION_SNAPSHOT_SCHEMA_VERSION + 1;
    assert!(RegionSnapshot::unseal(&wrong_schema).is_err());
    let mut future = snap.clone();
    future.schema_version = REGION_SNAPSHOT_SCHEMA_VERSION + 1;
    assert!(future.seal().is_err());

    let mut wrong_region = sealed.clone();
    wrong_region.region_id = "capital".into();
    assert!(RegionSnapshot::unseal(&wrong_region).is_err());
    let mut wrong_generation = sealed.clone();
    wrong_generation.owner_generation = 5;
    assert!(RegionSnapshot::unseal(&wrong_generation).is_err());

    let mut trailing = sealed;
    trailing.payload_bytes.push(0);
    trailing.sha256 = sha256_bytes(&trailing.payload_bytes);
    let err = RegionSnapshot::unseal(&trailing).expect_err("trailing bytes rejected");
    assert!(matches!(err, BackendError::Protocol(m) if m.contains("trailing")));
}

// ---------------------------------------------------------------- content validation

#[test]
fn content_validation_rejects_unknown_upgrade_targets_and_quest_objective_targets() {
    let base = load_catalog();
    base.validate_internal().unwrap();

    // Unknown recipe upgrade_target_item_id -> rejected (BE001-I03).
    let mut bad_upgrade = revision(&base, 2);
    bad_upgrade
        .recipes
        .get_mut("upgrade_frontier_weapon")
        .unwrap()
        .upgrade_target_item_id = Some("nonexistent_weapon".into());
    assert!(matches!(
        bad_upgrade.validate_internal(),
        Err(BackendError::ContentValidation(m)) if m.contains("upgrade_target_item_id")
    ));

    // Stackable upgrade_target_item_id -> rejected.
    let mut stack_upgrade = revision(&base, 2);
    stack_upgrade
        .recipes
        .get_mut("upgrade_frontier_weapon")
        .unwrap()
        .upgrade_target_item_id = Some("wood".into());
    assert!(matches!(
        stack_upgrade.validate_internal(),
        Err(BackendError::ContentValidation(m)) if m.contains("non-stackable")
    ));

    // Unknown recipe station_id -> rejected.
    let mut bad_station = revision(&base, 2);
    bad_station
        .recipes
        .get_mut("frontier_weapon_recipe")
        .unwrap()
        .station_id = Some("missing_anvil".into());
    assert!(matches!(
        bad_station.validate_internal(),
        Err(BackendError::ContentValidation(m)) if m.contains("unknown station")
    ));

    // Unknown targets for every QuestObjectiveKind -> rejected (BE001-I03).
    let bad_objectives = [
        (QuestObjectiveKind::KillCreature, "ghost_dragon"),
        (QuestObjectiveKind::CollectItem, "ghost_item"),
        (QuestObjectiveKind::DeliverItem, "ghost_item"),
        (QuestObjectiveKind::VisitRegion, "ghost_region"),
        (QuestObjectiveKind::InteractWithNpc, "ghost_npc"),
        (QuestObjectiveKind::CraftItem, "wood"), // exists as item, but no recipe crafts wood
        (QuestObjectiveKind::CraftItem, "ghost_craft"),
    ];
    for (kind, target) in bad_objectives {
        let mut bad_quest = revision(&base, 2);
        bad_quest
            .quests
            .get_mut("quest_first_hunt")
            .unwrap()
            .objectives = vec![QuestObjectiveDef {
            kind,
            target_id: target.into(),
            required_count: 1,
        }];
        assert!(
            matches!(
                bad_quest.validate_internal(),
                Err(BackendError::ContentValidation(m)) if m.contains("unknown target")
            ),
            "expected ContentValidation for {kind:?} -> {target}"
        );
    }

    // Zero required_count on a quest objective -> rejected.
    let mut zero_count = revision(&base, 2);
    zero_count
        .quests
        .get_mut("quest_first_hunt")
        .unwrap()
        .objectives[0]
        .required_count = 0;
    assert!(matches!(
        zero_count.validate_internal(),
        Err(BackendError::ContentValidation(_))
    ));

    // LiveContentManager also refuses staging a candidate with an invalid upgrade target.
    let mut live = LiveContentManager::new(base, 0);
    assert!(matches!(
        live.stage_candidate(bad_upgrade, &BTreeSet::new(), "ops"),
        Err(BackendError::ContentValidation(_))
    ));
}

// ---------------------------------------------------------------- metrics (BE025)

#[test]
fn metrics_track_sessions_handoffs_fencing_regions_and_tx_latency_without_dead_tick_fields() {
    use tbg_world_backend::accounts::{AccountRole, AuthConfig};
    use tbg_world_backend::engine::BackendEngine;

    let mut engine = BackendEngine::new(1, load_catalog(), AuthConfig::fast_test(), 1_000);
    let acc = engine
        .accounts
        .register(
            "metrics_u",
            None,
            "StrongPass!2026",
            AccountRole::Player,
            "ip1",
            1_000,
        )
        .unwrap();
    let c1 = engine.create_character(acc, "CapChar", "capital").unwrap();
    let _c2 = engine
        .create_character(acc, "ForChar", "outer_forest")
        .unwrap();
    engine.characters.get_mut(&c1).unwrap().x_cm = 1_200;
    engine.characters.get_mut(&c1).unwrap().z_cm = 800;

    // 1. Sessions and region player counts are fed live.
    assert_eq!(engine.metrics_snapshot_at(1_500).active_sessions, 0);
    let sess = engine
        .login("metrics_u", "StrongPass!2026", "ip1", 2_000)
        .unwrap();
    let snap = engine.metrics_snapshot_at(2_001);
    assert_eq!(snap.active_sessions, 1);
    assert_eq!(snap.active_regions, 2);
    assert_eq!(snap.region_players.get("capital"), Some(&1));
    assert_eq!(snap.region_players.get("outer_forest"), Some(&1));
    // Past session TTL -> active_sessions drops to 0.
    assert_eq!(
        engine
            .metrics_snapshot_at(sess.expires_at_ms + 1)
            .active_sessions,
        0
    );
    engine.accounts.logout(&sess.access_token, 2_010).unwrap();
    assert_eq!(engine.metrics_snapshot_at(2_011).active_sessions, 0);

    // 2. Rolling deploy handoff count, max pause ms, and fencing rejections are fed live.
    let dep = engine
        .deploy
        .begin_rolling_deploy(
            WorkerSlot::A,
            ReleaseCompatibility::CompatibleRolling,
            headroom(),
            3_000,
        )
        .unwrap();
    let g = engine
        .deploy
        .start_region_drain(dep, "outer_forest", 3_010)
        .unwrap();
    // Stale write while draining -> fencing rejection #1.
    assert!(
        engine
            .deploy
            .verify_owner_generation("outer_forest", WorkerSlot::A, g)
            .is_err()
    );
    let (_, next_g, _) = engine
        .deploy
        .commit_region_handoff(dep, snapshot("outer_forest", g), 3_055)
        .unwrap();
    engine
        .gateway
        .update_route("outer_forest", WorkerSlot::B, next_g, false)
        .unwrap();
    // Stale gateway reply from Worker A (gen 1) -> fencing rejection #2.
    assert!(
        engine
            .gateway
            .accept_worker_reply("outer_forest", WorkerSlot::A, g)
            .is_err()
    );
    // Stale route regression -> fencing rejection #3.
    assert!(
        engine
            .gateway
            .update_route("outer_forest", WorkerSlot::A, g, false)
            .is_err()
    );

    // 3. Economic transaction duration samples are recorded on real commits.
    engine
        .ledger
        .credit_from_mint(c1, 100, Uuid128::from_u128(1), "seed", 3_100)
        .unwrap();
    engine
        .npc_buy(
            c1,
            "frontier_trader",
            "healing_herb",
            1,
            1,
            Uuid128::from_u128(2),
            3_101,
        )
        .unwrap();
    assert_eq!(engine.economic_tx_sample_count(), 1);

    let after = engine.metrics_snapshot_at(3_102);
    assert_eq!(after.rolling_handoffs_total, 1);
    assert_eq!(after.rolling_handoff_pause_ms_max, 45);
    assert_eq!(after.fencing_rejections_total, 3);
    assert_eq!(after.economic_tx_total, 1);

    // 4. Prometheus output includes real metrics and omits removed dead tick metrics.
    let prom = after.render_prometheus();
    assert!(prom.contains("tbg_backend_active_sessions 0"));
    assert!(prom.contains("tbg_backend_rolling_handoffs_total 1"));
    assert!(prom.contains("tbg_backend_rolling_handoff_pause_ms_max 45"));
    assert!(prom.contains("tbg_backend_fencing_rejections_total 3"));
    assert!(prom.contains("tbg_backend_region_players{region=\"capital\"} 1"));
    assert!(prom.contains("tbg_backend_economic_tx_micros_p95 "));
    assert!(!prom.contains("tbg_backend_delayed_ticks_total"));
    assert!(!prom.contains("tbg_backend_tick_duration_micros_p95"));
    assert!(!prom.contains("tbg_backend_tick_duration_micros_p99"));
}

// ---------------------------------------------------------------- ADR-0028 & asset pack

#[test]
fn catalog_includes_adr0028_besta_tupi_and_all_new_animals_mounts_and_weapons() {
    use tbg_world_backend::accounts::{AccountRole, AuthConfig};
    use tbg_world_backend::content::BindPolicy;
    use tbg_world_backend::engine::BackendEngine;
    use tbg_world_backend::loot::{KillPosition, KillRewardKey};

    let catalog = load_catalog();

    // 1. Cross-validate EVERY visual_asset_id against assets/registry.json (rev 172+).
    let registry_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/registry.json");
    let registry_json = std::fs::read_to_string(&registry_path).expect("read assets/registry.json");
    let checked = catalog
        .validate_against_asset_registry(&registry_json)
        .expect("all new animals, mounts, saddles, and weapons resolve in assets/registry.json");
    assert!(checked >= 35, "expected >= 35 visual refs, got {checked}");

    // 2. Besta Tupi is aligned to ADR-0028.
    let besta = catalog.items.get("besta_tupi").expect("besta_tupi");
    assert_eq!(besta.attack_bonus, 8);
    assert_eq!(besta.range_cm, 1_200);
    assert_eq!(besta.cooldown_ticks, 28);
    assert_eq!(besta.reload_ticks, 18);
    assert_eq!(besta.max_durability, 120);
    assert_eq!(besta.visual_asset_id, "besta_tupi");
    assert!(!besta.placeholder_visual);

    // 3. Primitive frontier firearms & fitted saddles are real non-placeholder assets.
    for (id, expected_range, expected_bind) in [
        ("bacamarte_silex", 650, BindPolicy::BindOnEquip),
        ("carabina_explorador", 1_600, BindPolicy::BindOnEquip),
        ("carnotaurus_saddle", 0, BindPolicy::BindOnEquip),
        ("ankylosaurus_saddle", 0, BindPolicy::BindOnEquip),
    ] {
        let def = catalog.items.get(id).expect(id);
        assert_eq!(def.visual_asset_id, id);
        assert!(!def.placeholder_visual);
        assert_eq!(def.range_cm, expected_range);
        assert_eq!(def.bind_policy, expected_bind);
    }

    // 4. Terror Bird & Alpha Terror Bird creatures + all 6 Carnotaurus/Ankylosaurus mount palettes exist.
    assert!(catalog.creatures.contains_key("terror_bird"));
    assert!(
        catalog
            .creatures
            .get("terror_bird_alpha")
            .unwrap()
            .is_mini_boss
    );
    for mount_id in [
        "raptor_forest",
        "carnotaurus_forest",
        "carnotaurus_crimson",
        "carnotaurus_obsidian",
        "ankylosaurus_moss",
        "ankylosaurus_iron",
        "ankylosaurus_ember",
    ] {
        assert!(
            catalog
                .progression
                .mounts
                .iter()
                .any(|m| m.species_id == mount_id && m.visual_asset_id == mount_id),
            "missing mount species {mount_id}"
        );
    }

    // 5. End-to-end smoke: kill Terror Bird Alpha for loot and craft Bacamarte de Silex at capital_workbench.
    let mut engine = BackendEngine::new(1, catalog, AuthConfig::fast_test(), 1_000);
    let acc = engine
        .accounts
        .register(
            "pack_hunter",
            None,
            "StrongPass!2026",
            AccountRole::Player,
            "ip1",
            1_000,
        )
        .unwrap();
    let ch = engine
        .create_character(acc, "HunterPack", "outer_forest")
        .unwrap();
    {
        let cat = engine.catalog().clone();
        let profile = engine.characters.get_mut(&ch).unwrap();
        profile.grant_xp(800, &cat);
        assert!(profile.level >= 5);
        profile.unlock_mount("carnotaurus_forest", &cat).unwrap();
        profile.unlock_mount("ankylosaurus_moss", &cat).unwrap();
        profile.switch_mount("carnotaurus_forest").unwrap();
        profile.x_cm = 400;
        profile.z_cm = 400;
    }

    let kill_pos = KillPosition {
        region_id: "outer_forest".into(),
        x_cm: 600,
        z_cm: 400,
    };
    let mut rng = tbg_world_backend::ids::SeededRng::new(77);
    let kill = engine
        .settle_creature_kill_reward(
            ch,
            "terror_bird_alpha",
            &kill_pos,
            KillRewardKey {
                world_id: 1,
                region_run_id: Uuid128::from_u128(1),
                spawn_ordinal: 1,
            },
            &mut rng,
            Uuid128::from_u128(901),
            1_010,
        )
        .unwrap();
    assert_eq!(kill.tokens_granted, 38);
    assert!(
        kill.dropped_items
            .iter()
            .any(|item| item.item_id == "terror_bird_talon" && item.qty >= 1)
    );

    // Move to capital_workbench and craft bacamarte_silex.
    {
        let p = engine.characters.get_mut(&ch).unwrap();
        p.region_id = "capital".into();
        p.x_cm = 1_200;
        p.z_cm = 800;
    }
    engine
        .ledger
        .credit_from_mint(ch, 200, Uuid128::from_u128(902), "seed", 1_015)
        .unwrap();
    let cat = engine.catalog().clone();
    for (item_id, qty, seed) in [
        ("wood", 5u32, 903u128),
        ("animal_bone", 4, 904),
        ("toxodon_hide", 2, 905),
        ("capybara_pelt", 2, 906),
    ] {
        engine
            .inventories
            .get_mut(&ch)
            .unwrap()
            .add_stack(&cat, item_id, qty)
            .unwrap();
        engine.items.record_tx(
            Uuid128::from_u128(seed),
            Some(ch),
            item_id,
            None,
            qty as i32,
            "seed",
            1_016,
        );
    }
    let receipt = engine
        .craft_recipe(
            ch,
            "bacamarte_silex_recipe",
            None,
            Uuid128::from_u128(907),
            1_020,
        )
        .unwrap();
    assert_eq!(receipt.output_item_id, "bacamarte_silex");
    assert!(receipt.output_instance_id.is_some());
    engine.reconcile_economy().unwrap();
}
