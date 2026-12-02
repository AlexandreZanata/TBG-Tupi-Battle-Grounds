//! Live content revisions, recomputed digests, pins, rollbacks, territory PvP windows, and shop stock resync (`BE007`, `BE015`, `C021`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{Uuid128, sha256_bytes};
use tbg_world_backend::live_content::{
    ContentRevisionStatus, LiveContentManager, catalog_content_digest,
};
use tbg_world_backend::npc_shop::NpcShopState;
use tbg_world_backend::territories::TerritoryStore;

use crate::support::{copy_bundle_with_revision, load_catalog, revision, set_stock};

#[test]
fn content_revision_numbers_are_never_reused_after_rollback() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let none = BTreeSet::new();
    let initial = live.active_revision();
    let next = live
        .stage_candidate(revision(&base, initial + 1), &none, "ops")
        .unwrap();
    live.activate_staged(next, "ops", 10).unwrap();
    live.rollback_to_revision(initial, &none, "ops", 20)
        .unwrap();
    assert!(matches!(
        live.stage_candidate(revision(&base, next), &none, "ops"),
        Err(BackendError::ContentValidation(_))
    ));
    live.stage_candidate(revision(&base, next + 1), &none, "ops")
        .unwrap();
    // A staged revision cannot be overwritten either.
    assert!(
        live.stage_candidate(revision(&base, next + 1), &none, "ops")
            .is_err()
    );
}

#[test]
fn staged_digest_is_recomputed_never_trusted() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let none = BTreeSet::new();
    let mut forged = revision(&base, live.active_revision() + 1);
    forged.items.get_mut("healing_herb").unwrap().name = "Changed Herb".into();
    forged.bundle_sha256 = base.bundle_sha256;
    let expected = catalog_content_digest(&forged).unwrap();
    let staged = live.stage_candidate(forged, &none, "ops").unwrap();
    let rec = live
        .history()
        .into_iter()
        .find(|r| r.revision == staged)
        .unwrap();
    assert_ne!(rec.bundle_sha256, base.bundle_sha256);
    assert_eq!(rec.bundle_sha256, expected);
    assert_eq!(live.get_revision(staged).unwrap().bundle_sha256, expected);

    // Bundles staged from disk carry the loader's digest of the manifest bytes.
    let dir = copy_bundle_with_revision(staged + 1);
    let disk_revision = live.stage_bundle_dir(&dir, &none, "ops").unwrap();
    let manifest = fs::read(dir.join("manifest.json")).unwrap();
    let rec = live
        .history()
        .into_iter()
        .find(|r| r.revision == disk_revision)
        .unwrap();
    assert_eq!(rec.bundle_sha256, sha256_bytes(&manifest));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rollback_targets_only_older_previously_active_revisions() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let initial = live.active_revision();
    let next = initial + 1;
    let staged = initial + 2;
    let none = BTreeSet::new();
    live.stage_candidate(revision(&base, next), &none, "ops")
        .unwrap();
    live.activate_staged(next, "ops", 10).unwrap();
    live.stage_candidate(revision(&base, staged), &none, "ops")
        .unwrap();
    // Staged (never active), the active one itself, and unknown revisions are refused.
    assert!(live.rollback_to_revision(staged, &none, "ops", 20).is_err());
    assert!(live.rollback_to_revision(next, &none, "ops", 20).is_err());
    assert!(
        live.rollback_to_revision(staged + 1, &none, "ops", 20)
            .is_err()
    );
    live.rollback_to_revision(initial, &none, "ops", 20)
        .unwrap();
    // The previously activated revision is now newer than the rollback target.
    assert!(live.rollback_to_revision(next, &none, "ops", 30).is_err());
    assert_eq!(live.active_revision(), initial);
    let status: BTreeMap<_, _> = live
        .history()
        .into_iter()
        .map(|r| (r.revision, r.status))
        .collect();
    assert_eq!(status[&next], ContentRevisionStatus::RolledBack);
    assert_eq!(status[&staged], ContentRevisionStatus::Staged);
}

#[test]
fn pinned_operations_block_activation_and_rollback() {
    let base = load_catalog();
    let mut live = LiveContentManager::new(base.clone(), 0);
    let initial = live.active_revision();
    let next = initial + 1;
    let none = BTreeSet::new();
    live.stage_candidate(revision(&base, next), &none, "ops")
        .unwrap();
    let pinned = live.pin_active_revision();
    assert!(matches!(
        live.activate_staged(next, "ops", 10),
        Err(BackendError::InvalidState(_))
    ));
    live.release_pin(pinned);
    live.activate_staged(next, "ops", 11).unwrap();
    let pinned = live.pin_active_revision();
    assert!(
        live.rollback_to_revision(initial, &none, "ops", 12)
            .is_err()
    );
    live.release_pin(pinned);
    live.rollback_to_revision(initial, &none, "ops", 13)
        .unwrap();
}

// ---------------------------------------------------------------- territories

#[test]
fn contest_window_pvp_ends_with_the_window() {
    let catalog = load_catalog();
    let mut store = TerritoryStore::from_catalog(&catalog);
    store
        .open_contest_window("outer_forest_outpost", true, 10_000)
        .unwrap();
    assert!(store.is_pvp_active_in_region("outer-forest", 9_999));
    assert!(!store.is_pvp_active_in_region("outer-forest", 10_000));
    assert!(!store.is_pvp_active_in_region("capital", 9_999));
    // The window never turns into permanent baseline PvP.
    assert!(!store.is_pvp_enabled_in_region("outer-forest"));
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

    let mut next = revision(&catalog, catalog.revision + 1);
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

    let mut removed = revision(&catalog, catalog.revision + 2);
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
    let mut v2 = revision(&v1, v1.revision + 1);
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
    let mut v3 = revision(&v1, v1.revision + 2);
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
