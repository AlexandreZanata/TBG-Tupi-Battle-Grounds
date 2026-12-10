//! Session takeover, rolling deploy fencing/recovery, DB outage fail-closed, and live content (`BE014`, `BE015`, `BE018`, `BE020`).

use std::collections::BTreeMap;

use tbg_world_backend::accounts::AccountRole;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{SeededRng, Uuid128};
use tbg_world_backend::loot::{KillPosition, KillRewardKey};
use tbg_world_backend::rolling_deploy::{HostHeadroom, ReleaseCompatibility, WorkerSlot};
use tbg_world_backend::snapshots::{
    CharacterSimSnapshot, CreatureSimSnapshot, REGION_SNAPSHOT_SCHEMA_VERSION, RegionSnapshot,
};

use crate::support::{new_test_engine, setup_player};

#[test]
fn scenario_10_session_takeover_invalidates_old_queued_commands() {
    let mut engine = new_test_engine();
    let (_, cid) = setup_player(&mut engine, "takeover_u", "Takeover", 0, 1);

    let s1 = engine
        .login("takeover_u", "StrongPass!2026", "ip1", 2_000)
        .unwrap();
    engine
        .authorize_character_command(&s1.access_token, s1.session_generation, cid, 2_001)
        .expect("session 1 valid");

    // Second login replaces session 1 and advances session_generation!
    let s2 = engine
        .login("takeover_u", "StrongPass!2026", "ip2", 3_000)
        .unwrap();
    assert!(s2.session_generation > s1.session_generation);

    // Old token and old generation queued commands are rejected immediately.
    let stale_err = engine
        .authorize_character_command(&s1.access_token, s1.session_generation, cid, 3_001)
        .expect_err("superseded session must be rejected");
    assert!(matches!(stale_err, BackendError::SessionSuperseded { .. }));

    let stale_gen_err = engine
        .authorize_character_command(&s2.access_token, s1.session_generation, cid, 3_002)
        .expect_err("stale queued generation must be rejected");
    assert!(matches!(
        stale_gen_err,
        BackendError::SessionSuperseded { .. }
    ));

    // Recovery token flow also invalidates prior sessions and allows login with new password.
    let rec = engine
        .accounts
        .start_password_recovery("takeover_u", 4_000)
        .unwrap()
        .expect("a known account gets a recovery token");
    engine
        .accounts
        .complete_password_recovery(&rec, "NewStrongPass!99", 4_100)
        .unwrap();
    assert!(
        engine
            .accounts
            .authenticate(&s2.access_token, None, 4_200)
            .is_err()
    );
    engine
        .login("takeover_u", "NewStrongPass!99", "ip2", 4_300)
        .unwrap();
}

#[test]
fn scenario_11_rolling_deploy_fencing_miniboss_preservation_and_crash_recovery() {
    let mut engine = new_test_engine();
    let dep_id = engine
        .deploy
        .begin_rolling_deploy(
            WorkerSlot::A,
            ReleaseCompatibility::CompatibleRolling,
            HostHeadroom {
                free_ram_mib: 8_192,
                free_disk_gib: 51,
                cpu_utilization_pct: 35,
            },
            5_000,
        )
        .unwrap();

    // Drain outer_forest and hand off snapshot with mini-boss kill counter = 7!
    let gen_a = engine
        .deploy
        .start_region_drain(dep_id, "outer-forest", 5_010)
        .unwrap();
    assert_eq!(gen_a, 1);

    let mut counters = BTreeMap::new();
    counters.insert("forest_heavy_herd".to_string(), 7);
    let snap = RegionSnapshot {
        schema_version: REGION_SNAPSHOT_SCHEMA_VERSION,
        region_id: "outer-forest".into(),
        region_run_id: Uuid128::from_u128(900),
        owner_generation: gen_a,
        tick_number: 42_000,
        content_revision: 1,
        rng_state: 987_654,
        characters: vec![CharacterSimSnapshot {
            character_id: 1,
            x_cm: 100,
            z_cm: 200,
            hp: 120,
            in_combat: false,
            target_entity_id: None,
            cooldowns_ms: BTreeMap::new(),
        }],
        creatures: vec![CreatureSimSnapshot {
            entity_id: 10,
            creature_id: "toxodon".into(),
            spawn_ordinal: 12,
            x_cm: 500,
            z_cm: 600,
            hp: 190,
            aggro_target: None,
            respawn_at_ms: None,
        }],
        spawn_timers_ms: BTreeMap::new(),
        mini_boss_counters: counters,
        active_event_occurrences: vec![("ancestral_hunt".into(), 1)],
        pending_transfers: vec![],
        captured_at_ms: 5_020,
    };
    let (new_slot, gen_b, loaded) = engine
        .deploy
        .commit_region_handoff(dep_id, snap.clone(), 5_050)
        .unwrap();
    assert_eq!(new_slot, WorkerSlot::B);
    assert_eq!(gen_b, 2);
    assert_eq!(loaded.mini_boss_counters["forest_heavy_herd"], 7);
    engine
        .gateway
        .update_route("outer-forest", WorkerSlot::B, gen_b, false)
        .unwrap();

    // Stale Worker A (gen 1) attempting checkpoint write or gateway reply is FENCED!
    let stale_sealed = snap.seal().unwrap();
    let write_err = engine
        .deploy
        .persist_checkpoint(WorkerSlot::A, stale_sealed)
        .expect_err("stale worker checkpoint must be fenced");
    assert!(matches!(
        write_err,
        BackendError::StaleOwnerGeneration {
            expected: 2,
            provided: 1
        }
    ));
    assert!(
        engine
            .gateway
            .accept_worker_reply("outer-forest", WorkerSlot::A, 1)
            .is_err()
    );

    // Simulate crash during capital drain -> recover from durable deployment_journal!
    engine
        .deploy
        .start_region_drain(dep_id, "capital", 5_100)
        .unwrap();
    let recovered = engine
        .deploy
        .recover_interrupted_deploy(dep_id, 5_200)
        .unwrap();
    // capital was draining (not committed), so recovery bumps its generation forward to 2 on Worker A;
    // outer_forest had already committed to Worker B (gen 2) and stays on Worker B!
    assert_eq!(engine.deploy.ownership["capital"].owner_slot, WorkerSlot::A);
    assert_eq!(engine.deploy.ownership["capital"].owner_generation, 2);
    assert_eq!(
        engine.deploy.ownership["outer-forest"].owner_slot,
        WorkerSlot::B
    );
    // Every region with backend creatures is owned, so the ADR-0069/0071 hunting grounds and trail
    // forests that now hold species are recovered with the original six.
    assert_eq!(
        recovered,
        vec![
            ("ancient-highlands".into(), WorkerSlot::A, 1),
            ("bandit-city".into(), WorkerSlot::A, 1),
            ("beginners-city".into(), WorkerSlot::A, 1),
            ("capital".into(), WorkerSlot::A, 2),
            ("frozen-desert".into(), WorkerSlot::A, 1),
            ("outer-forest".into(), WorkerSlot::B, 2),
            ("river-basin".into(), WorkerSlot::A, 1),
            ("sand-desert".into(), WorkerSlot::A, 1),
            ("scorched-lands".into(), WorkerSlot::A, 1),
            ("trail-forest-1".into(), WorkerSlot::A, 1),
            ("trail-forest-2".into(), WorkerSlot::A, 1),
            ("trail-forest-3".into(), WorkerSlot::A, 1),
            ("trail-forest-4".into(), WorkerSlot::A, 1),
            ("trail-forest-5".into(), WorkerSlot::A, 1),
        ]
    );

    // Forward-generation rollback from B -> A advances generation to 3 (NEVER reuses 1!).
    let rolled_gen = engine
        .deploy
        .rollback_region_forward("outer-forest", WorkerSlot::A, 5_300)
        .unwrap();
    assert_eq!(rolled_gen, 3);
}

#[test]
fn scenario_12_database_outage_fails_closed_without_phantom_mint() {
    let mut engine = new_test_engine();
    let (_, hunter) = setup_player(&mut engine, "db_out_u", "DbOutUser", 50, 1);
    engine.set_db_available(false);
    assert!(!engine.metrics_snapshot().readiness().ready);

    engine.characters.get_mut(&hunter).unwrap().region_id = "outer-forest".into();
    let kill_pos = KillPosition::new("outer-forest", 1_200, 800);
    let mut rng = SeededRng::new(9);
    let key = KillRewardKey {
        world_id: 1,
        region_run_id: Uuid128::from_u128(700),
        spawn_ordinal: 1,
    };
    let err = engine
        .settle_creature_kill_reward(
            hunter,
            "capybara",
            &kill_pos,
            key,
            &mut rng,
            Uuid128::from_u128(701),
            2_000,
        )
        .expect_err("economic write must fail closed when DB unavailable");
    assert!(matches!(err, BackendError::DatabaseUnavailable(_)));
    assert_eq!(engine.ledger.balance(hunter).available, 50);

    // Restore DB -> readiness recovers and economy remains 100% consistent.
    engine.set_db_available(true);
    assert!(engine.metrics_snapshot().readiness().ready);
    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_13_npc_price_revision_mismatch_and_live_content_publish_rollback() {
    let mut engine = new_test_engine();
    let (_, buyer) = setup_player(&mut engine, "shop_u", "ShopUser", 500, 1);
    let old_revision = engine.catalog().revision;
    let old_price_revision = engine.catalog().shops["frontier_trader"].price_revision;
    let next_price_revision = old_price_revision + 1;

    // Wrong price_revision rejected cleanly.
    let err = engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            next_price_revision,
            Uuid128::from_u128(801),
            2_000,
        )
        .expect_err("stale price revision must fail");
    assert!(matches!(
        err,
        BackendError::PriceRevisionMismatch {
            expected,
            actual,
        } if expected == old_price_revision && actual == next_price_revision
    ));

    // Publish the next catalog revision and advance its shop price revision.
    let mut next_catalog = engine.catalog().clone();
    next_catalog.revision = old_revision + 1;
    next_catalog
        .shops
        .get_mut("frontier_trader")
        .unwrap()
        .price_revision = next_price_revision;
    let active_rev = engine
        .admin_publish_content(
            "admin_alex",
            AccountRole::Admin,
            next_catalog,
            "rebalance frontier herb price revision",
            Uuid128::from_u128(802),
            3_000,
        )
        .unwrap();
    assert_eq!(active_rev, old_revision + 1);

    // Removing an item referenced in player inventory must be rejected!
    engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            next_price_revision,
            Uuid128::from_u128(803),
            3_010,
        )
        .unwrap();
    let mut invalid_catalog = engine.catalog().clone();
    invalid_catalog.revision = active_rev + 1;
    invalid_catalog.items.remove("healing_herb");
    assert!(
        engine
            .admin_publish_content(
                "admin_alex",
                AccountRole::Admin,
                invalid_catalog,
                "attempt invalid removal",
                Uuid128::from_u128(804),
                3_020,
            )
            .is_err()
    );

    // Compatible rollback to the original revision succeeds and is audited.
    let rolled = engine
        .admin_rollback_content(
            "admin_alex",
            AccountRole::Admin,
            old_revision,
            "revert test price revision",
            Uuid128::from_u128(805),
            3_030,
        )
        .unwrap();
    assert_eq!(rolled, old_revision);
    assert!(engine.admin_audit_logs().len() >= 2);
    engine.reconcile_economy().expect("economy reconciled");
}
