//! Integrity, concurrency, fault-injection, fencing and economy reconciliation scenarios (14; §43).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::{BackendCatalog, EquipSlot};
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::gateway::{decode_uds_frame, encode_uds_frame};
use tbg_world_backend::ids::{SeededRng, Uuid128};
use tbg_world_backend::items::ItemLocation;
use tbg_world_backend::loot::{KillPosition, KillRewardKey};
use tbg_world_backend::marketplace::MarketSearchQuery;
use tbg_world_backend::protocol::{
    DOMAIN_PROTOCOL_VERSION, DomainCommand, DomainEnvelope, decode_envelope, encode_envelope,
};
use tbg_world_backend::quests::QuestStatus;
use tbg_world_backend::rolling_deploy::{HostHeadroom, ReleaseCompatibility, WorkerSlot};
use tbg_world_backend::snapshots::{
    CharacterSimSnapshot, CreatureSimSnapshot, REGION_SNAPSHOT_SCHEMA_VERSION, RegionSnapshot,
};
use tbg_world_backend::social::{ChatChannel, GuildRole};
use tbg_world_backend::trade::TradeState;
use tbg_world_backend::transactions::DomainEvent;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn load_catalog() -> BackendCatalog {
    BackendCatalog::load_from_dir(&repo_root().join("content/backend"))
        .expect("declarative backend catalog must load and pass SHA-256 checks")
}

fn new_test_engine() -> BackendEngine {
    BackendEngine::new(1, load_catalog(), AuthConfig::fast_test(), 1_000)
}

fn setup_player(
    engine: &mut BackendEngine,
    username: &str,
    name: &str,
    tokens: i64,
    op_seed: u128,
) -> (u64, u64) {
    let acc = engine
        .accounts
        .register(
            username,
            None,
            "StrongPass!2026",
            AccountRole::Player,
            username,
            1_000,
        )
        .expect("register account");
    let cid = engine
        .create_character(acc, name, "capital")
        .expect("create character");
    if let Some(p) = engine.characters.get_mut(&cid) {
        p.x_cm = 1_200;
        p.z_cm = 800;
    }
    if tokens > 0 {
        engine
            .ledger
            .credit_from_mint(cid, tokens, Uuid128::from_u128(op_seed), "test_seed", 1_000)
            .expect("seed tokens");
    }
    (acc, cid)
}

#[test]
fn scenario_01_content_manifest_and_asset_registry_cross_validation() {
    let catalog = load_catalog();
    assert!(catalog.items.len() >= 15);
    let registry_json =
        fs::read_to_string(repo_root().join("assets/registry.json")).expect("read registry.json");
    let checked = catalog
        .validate_against_asset_registry(&registry_json)
        .expect("all visual_asset_id values must exist in assets/registry.json");
    assert!(checked >= 20);
}

#[test]
fn scenario_02_two_buyers_race_for_last_marketplace_item() {
    let mut engine = new_test_engine();
    let (_, seller) = setup_player(&mut engine, "seller_m", "SellerOne", 0, 1);
    let (_, buyer_a) = setup_player(&mut engine, "buyer_a", "BuyerAlpha", 500, 2);
    let (_, buyer_b) = setup_player(&mut engine, "buyer_b", "BuyerBeta", 500, 3);

    // Mint unique weapon and list it on marketplace (moves into MarketEscrow).
    let cat = engine.catalog().clone();
    let inv = engine.inventories.get_mut(&seller).unwrap();
    inv.deliver_reward_item(
        &cat,
        &mut engine.items,
        "besta_tupi",
        1,
        Uuid128::from_u128(10),
        "test_grant",
        1_000,
    )
    .unwrap();
    let weapon_id = inv.slots.values().next().unwrap().instance_id.unwrap();
    let listing_id = engine
        .market_list_instance(
            seller,
            weapon_id,
            200,
            60_000,
            Uuid128::from_u128(11),
            2_000,
        )
        .unwrap();

    // Buyer A wins the race; Buyer B is cleanly rejected without balance mutation.
    let tx = engine
        .market_buy(buyer_a, listing_id, Uuid128::from_u128(12), 3_000)
        .expect("buyer A buys listing");
    assert_eq!(tx.gross_price, 200);
    assert_eq!(tx.fee_amount, 10); // 5% fee
    assert_eq!(tx.net_seller_amount, 190);

    let err = engine
        .market_buy(buyer_b, listing_id, Uuid128::from_u128(13), 3_001)
        .expect_err("second buyer must fail cleanly");
    assert!(matches!(err, BackendError::InvalidState(_)));
    assert_eq!(engine.ledger.balance(buyer_b).available, 500);
    assert_eq!(engine.ledger.balance(buyer_a).available, 300);
    assert_eq!(engine.ledger.balance(seller).available, 190);

    let recon = engine.reconcile_economy().expect("economy reconciled");
    assert_eq!(recon.ledger.total_fee_sink, 10);
}

#[test]
fn scenario_03_unique_weapon_offered_in_two_simultaneous_trades_rejected() {
    let mut engine = new_test_engine();
    let (_, alice) = setup_player(&mut engine, "alice_t", "Alice", 100, 1);
    let (_, bob) = setup_player(&mut engine, "bob_t", "Bob", 100, 2);
    let (_, carol) = setup_player(&mut engine, "carol_t", "Carol", 100, 3);

    let cat = engine.catalog().clone();
    engine
        .inventories
        .get_mut(&alice)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "besta_tupi",
            1,
            Uuid128::from_u128(20),
            "grant",
            1_000,
        )
        .unwrap();
    let weapon_id = engine.inventories[&alice]
        .slots
        .values()
        .next()
        .unwrap()
        .instance_id
        .unwrap();

    let t1 = engine
        .trade_request(alice, bob, Uuid128::from_u128(14), 2_000)
        .unwrap();
    engine
        .trade_accept(t1, bob, Uuid128::from_u128(15), 2_001)
        .unwrap();
    let t2 = engine
        .trade_request(alice, carol, Uuid128::from_u128(16), 2_002)
        .unwrap();
    engine
        .trade_accept(t2, carol, Uuid128::from_u128(17), 2_003)
        .unwrap();

    engine
        .trade_add_instance(t1, alice, weapon_id, Uuid128::from_u128(18), 2_010)
        .unwrap();
    let dup_err = engine
        .trade_add_instance(t2, alice, weapon_id, Uuid128::from_u128(19), 2_011)
        .expect_err("weapon already escrowed in trade 1 must be rejected in trade 2");
    assert!(matches!(dup_err, BackendError::ItemUnavailable(_)));

    // Complete trade 1 and verify Bob exclusively owns weapon_id.
    let rev = engine.trades[&t1].offer_revision;
    engine
        .trade_lock(t1, alice, Uuid128::from_u128(20_1), 2_020)
        .unwrap();
    engine
        .trade_lock(t1, bob, Uuid128::from_u128(20_2), 2_021)
        .unwrap();
    engine
        .trade_confirm(t1, alice, rev, Uuid128::from_u128(21), 2_022)
        .unwrap();
    let state = engine
        .trade_confirm(t1, bob, rev, Uuid128::from_u128(22), 2_023)
        .unwrap();
    assert_eq!(state, TradeState::Completed);
    assert_eq!(
        engine.items.get(weapon_id).unwrap().owner_character_id,
        Some(bob)
    );
    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_04_spending_reserved_balance_is_rejected() {
    let mut engine = new_test_engine();
    let (_, alice) = setup_player(&mut engine, "alice_res", "AliceRes", 100, 1);
    let (_, bob) = setup_player(&mut engine, "bob_res", "BobRes", 50, 2);

    let tid = engine
        .trade_request(alice, bob, Uuid128::from_u128(27), 2_000)
        .unwrap();
    engine
        .trade_accept(tid, bob, Uuid128::from_u128(28), 2_001)
        .unwrap();
    engine
        .trade_set_tokens(tid, alice, 90, Uuid128::from_u128(29), 2_002)
        .unwrap();

    // Alice only has 10 available now; buying a 15-token healing herb must fail!
    let err = engine
        .npc_buy(
            alice,
            "frontier_trader",
            "healing_herb",
            1,
            1,
            Uuid128::from_u128(30),
            2_010,
        )
        .expect_err("cannot spend reserved balance");
    assert!(matches!(
        err,
        BackendError::InsufficientFunds {
            available: 10,
            required: 15
        }
    ));

    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_05_full_inventory_spills_to_bounded_pending_box_and_fails_when_full() {
    let mut engine = new_test_engine();
    let (_, hunter) = setup_player(&mut engine, "hunter_inv", "HunterInv", 0, 1);
    let cat = engine.catalog().clone();

    // Fill all 30 inventory slots with unique Besta Tupi weapons.
    {
        let inv = engine.inventories.get_mut(&hunter).unwrap();
        for i in 0..30u128 {
            let spilled = inv
                .deliver_reward_item(
                    &cat,
                    &mut engine.items,
                    "besta_tupi",
                    1,
                    Uuid128::from_u128(100 + i),
                    "fill_inv",
                    1_000,
                )
                .unwrap();
            assert!(!spilled);
        }
        assert_eq!(inv.slots.len(), 30);
    }

    // Kill reward overflows cleanly into pending reward box.
    engine.characters.get_mut(&hunter).unwrap().region_id = "outer_forest".into();
    let kill_pos = KillPosition::new("outer_forest", 1_200, 800);
    let mut rng = SeededRng::new(42);
    let key = KillRewardKey {
        world_id: 1,
        region_run_id: Uuid128::from_u128(500),
        spawn_ordinal: 1,
    };
    let out = engine
        .settle_creature_kill_reward(
            hunter,
            "capybara",
            &kill_pos,
            key,
            &mut rng,
            Uuid128::from_u128(200),
            2_000,
        )
        .expect("overflow reward must spill to pending box");
    assert!(out.spilled_to_pending);
    assert_eq!(engine.inventories[&hunter].pending_rewards.len(), 1);

    // Fill remaining 19 pending slots so pending box reaches its cap (20).
    for i in 1..20u128 {
        let k = KillRewardKey {
            world_id: 1,
            region_run_id: Uuid128::from_u128(500),
            spawn_ordinal: 1 + i as u64,
        };
        engine
            .settle_creature_kill_reward(
                hunter,
                "capybara",
                &kill_pos,
                k,
                &mut rng,
                Uuid128::from_u128(200 + i),
                2_000 + i as u64,
            )
            .unwrap();
    }
    let bal_before = engine.ledger.balance(hunter).available;

    // 21st overflow must fail cleanly with PendingRewardsFull and zero partial wallet/item mutation!
    let k_full = KillRewardKey {
        world_id: 1,
        region_run_id: Uuid128::from_u128(500),
        spawn_ordinal: 99,
    };
    let err = engine
        .settle_creature_kill_reward(
            hunter,
            "capybara",
            &kill_pos,
            k_full,
            &mut rng,
            Uuid128::from_u128(299),
            3_000,
        )
        .expect_err("full pending box must reject cleanly");
    assert_eq!(err, BackendError::PendingRewardsFull);
    assert_eq!(engine.ledger.balance(hunter).available, bal_before);
    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_06_duplicate_kill_reward_and_idempotent_retry_vs_payload_conflict() {
    let mut engine = new_test_engine();
    let (_, hunter) = setup_player(&mut engine, "hunter_dup", "HunterDup", 0, 1);
    engine.characters.get_mut(&hunter).unwrap().region_id = "outer_forest".into();
    let kill_pos = KillPosition::new("outer_forest", 1_200, 800);
    let mut rng = SeededRng::new(77);
    let key = KillRewardKey {
        world_id: 1,
        region_run_id: Uuid128::from_u128(600),
        spawn_ordinal: 7,
    };
    let r1 = engine
        .settle_creature_kill_reward(
            hunter,
            "toxodon",
            &kill_pos,
            key,
            &mut rng,
            Uuid128::from_u128(301),
            2_000,
        )
        .unwrap();
    let bal_after_first = engine.ledger.balance(hunter).available;
    // Replay same kill key with different op ID -> exact original outcome, zero double grant!
    let r2 = engine
        .settle_creature_kill_reward(
            hunter,
            "toxodon",
            &kill_pos,
            key,
            &mut rng,
            Uuid128::from_u128(302),
            2_001,
        )
        .unwrap();
    assert_eq!(r1, r2);
    assert_eq!(engine.ledger.balance(hunter).available, bal_after_first);

    // Retry after commit with lost response (NPC buy same op_id + same payload -> replay receipt).
    engine.characters.get_mut(&hunter).unwrap().region_id = "capital".into();
    let op_buy = Uuid128::from_u128(305);
    engine
        .ledger
        .credit_from_mint(hunter, 100, Uuid128::from_u128(304), "seed", 2_005)
        .unwrap();
    let b1 = engine
        .npc_buy(
            hunter,
            "frontier_trader",
            "healing_herb",
            2,
            1,
            op_buy,
            2_010,
        )
        .unwrap();
    let bal_after_buy = engine.ledger.balance(hunter).available;
    let b2 = engine
        .npc_buy(
            hunter,
            "frontier_trader",
            "healing_herb",
            2,
            1,
            op_buy,
            2_011,
        )
        .unwrap();
    assert_eq!(b1, b2);
    assert_eq!(engine.ledger.balance(hunter).available, bal_after_buy);

    // Same op_id with DIFFERENT payload -> IdempotencyConflict!
    let conflict = engine
        .npc_buy(
            hunter,
            "frontier_trader",
            "healing_herb",
            3,
            1,
            op_buy,
            2_012,
        )
        .expect_err("reused operation_id with altered payload must fail");
    assert!(matches!(conflict, BackendError::IdempotencyConflict(_)));
    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_07_crafting_failure_rolls_back_atomically_and_success_crafts_and_upgrades() {
    let mut engine = new_test_engine();
    let (_, crafter) = setup_player(&mut engine, "crafter_1", "CrafterOne", 10, 1);
    let cat = engine.catalog().clone();
    {
        let inv = engine.inventories.get_mut(&crafter).unwrap();
        for (idx, (item_id, qty)) in [("wood", 4), ("animal_bone", 3), ("toxodon_hide", 2)]
            .into_iter()
            .enumerate()
        {
            inv.deliver_reward_item(
                &cat,
                &mut engine.items,
                item_id,
                qty,
                Uuid128::from_u128(390 + idx as u128),
                "test_seed",
                1_000,
            )
            .unwrap();
        }
    }

    // Fee is 20 tokens, player only has 10 -> must fail atomically keeping ALL inputs & coins untouched!
    let err = engine
        .craft_recipe(
            crafter,
            "frontier_weapon_recipe",
            None,
            Uuid128::from_u128(401),
            2_000,
        )
        .expect_err("insufficient tokens must abort craft");
    assert!(matches!(err, BackendError::InsufficientFunds { .. }));
    assert_eq!(engine.inventories[&crafter].count_available("wood"), 4);
    assert_eq!(
        engine.inventories[&crafter].count_available("animal_bone"),
        3
    );
    assert_eq!(
        engine.inventories[&crafter].count_available("toxodon_hide"),
        2
    );
    assert_eq!(engine.ledger.balance(crafter).available, 10);

    // Add funds and succeed!
    engine
        .ledger
        .credit_from_mint(crafter, 100, Uuid128::from_u128(402), "seed", 2_005)
        .unwrap();
    let receipt = engine
        .craft_recipe(
            crafter,
            "frontier_weapon_recipe",
            None,
            Uuid128::from_u128(403),
            2_010,
        )
        .expect("craft succeeds");
    let weapon_id = receipt.output_instance_id.expect("minted frontier_weapon");
    assert_eq!(engine.inventories[&crafter].count_available("wood"), 0);

    // Level up crafter to 2, equip weapon, verify derived stats, wear durability to 0 (stats drop), repair, and upgrade!
    engine
        .characters
        .get_mut(&crafter)
        .unwrap()
        .grant_xp(150, &cat);
    engine
        .equip_item(crafter, weapon_id, EquipSlot::Weapon)
        .unwrap();
    let intact = engine.derived_stats(crafter).unwrap();
    engine.equipment[&crafter].apply_wear(&mut engine.items, EquipSlot::Weapon, 150);
    let broken = engine.derived_stats(crafter).unwrap();
    assert!(broken.attack < intact.attack);
    let repair_fee = engine
        .repair_item(crafter, weapon_id, Uuid128::from_u128(404), 2_020)
        .unwrap();
    assert!(repair_fee > 0);
    assert_eq!(engine.derived_stats(crafter).unwrap().attack, intact.attack);

    // Upgrade weapon (+1) and confirm attack rises further.
    {
        let inv = engine.inventories.get_mut(&crafter).unwrap();
        inv.deliver_reward_item(
            &cat,
            &mut engine.items,
            "animal_bone",
            2,
            Uuid128::from_u128(394),
            "test_seed",
            2_025,
        )
        .unwrap();
        inv.deliver_reward_item(
            &cat,
            &mut engine.items,
            "rare_fossil",
            1,
            Uuid128::from_u128(395),
            "test_seed",
            2_026,
        )
        .unwrap();
    }
    let up = engine
        .craft_recipe(
            crafter,
            "upgrade_frontier_weapon",
            Some(weapon_id),
            Uuid128::from_u128(405),
            2_030,
        )
        .unwrap();
    assert_eq!(up.upgraded_level, Some(1));
    assert!(engine.derived_stats(crafter).unwrap().attack > intact.attack);
    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_08_disconnect_during_trade_releases_escrow_safely() {
    let mut engine = new_test_engine();
    let (_, a) = setup_player(&mut engine, "disc_a", "DiscA", 200, 1);
    let (_, b) = setup_player(&mut engine, "disc_b", "DiscB", 200, 2);
    let cat = engine.catalog().clone();
    engine
        .inventories
        .get_mut(&a)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "besta_tupi",
            1,
            Uuid128::from_u128(501),
            "grant",
            1_000,
        )
        .unwrap();
    let inst = engine.inventories[&a]
        .slots
        .values()
        .next()
        .unwrap()
        .instance_id
        .unwrap();

    let tid = engine
        .trade_request(a, b, Uuid128::from_u128(502), 2_000)
        .unwrap();
    engine
        .trade_accept(tid, b, Uuid128::from_u128(503), 2_001)
        .unwrap();
    engine
        .trade_set_tokens(tid, a, 75, Uuid128::from_u128(504), 2_002)
        .unwrap();
    engine
        .trade_add_instance(tid, a, inst, Uuid128::from_u128(505), 2_003)
        .unwrap();
    engine
        .trade_lock(tid, a, Uuid128::from_u128(506), 2_004)
        .unwrap();
    assert_eq!(engine.ledger.balance(a).reserved, 75);

    // Disconnect cancels trade and returns all escrowed tokens and unique items cleanly.
    let st = engine
        .trade_cancel_or_disconnect(tid, false, Uuid128::from_u128(507), 16_000)
        .unwrap();
    assert_eq!(st, TradeState::Cancelled);
    assert_eq!(engine.ledger.balance(a).reserved, 0);
    assert_eq!(engine.ledger.balance(a).available, 200);
    assert!(matches!(
        engine.items.get(inst).unwrap().location,
        ItemLocation::Inventory { character_id, .. } if character_id == a
    ));
    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_09_expired_marketplace_listing_purchase_rejected_and_reclaimable() {
    let mut engine = new_test_engine();
    let (_, seller) = setup_player(&mut engine, "exp_s", "ExpSeller", 0, 1);
    let (_, buyer) = setup_player(&mut engine, "exp_b", "ExpBuyer", 300, 2);
    let cat = engine.catalog().clone();
    engine
        .inventories
        .get_mut(&seller)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "wood",
            10,
            Uuid128::from_u128(600),
            "test_seed",
            1_000,
        )
        .unwrap();

    let lid = engine
        .market_list_stack(
            seller,
            "wood",
            10,
            50,
            5_000,
            Uuid128::from_u128(601),
            10_000,
        )
        .unwrap();
    // Search before expiry finds it; purchase after expiry fails cleanly.
    let page = engine
        .market_search(&MarketSearchQuery::default(), 12_000)
        .unwrap();
    assert_eq!(page.total_matches, 1);

    let err = engine
        .market_buy(buyer, lid, Uuid128::from_u128(602), 15_001)
        .expect_err("expired listing must reject buyer");
    assert!(matches!(err, BackendError::Expired(_)));
    assert_eq!(engine.ledger.balance(buyer).available, 300);

    // Seller reclaims expired listing back to inventory.
    engine
        .market_cancel_or_reclaim(seller, lid, Uuid128::from_u128(603), 15_002)
        .unwrap();
    assert_eq!(engine.inventories[&seller].count_available("wood"), 10);
    engine.reconcile_economy().expect("economy reconciled");
}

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
        .start_region_drain(dep_id, "outer_forest", 5_010)
        .unwrap();
    assert_eq!(gen_a, 1);

    let mut counters = BTreeMap::new();
    counters.insert("forest_heavy_herd".to_string(), 7);
    let snap = RegionSnapshot {
        schema_version: REGION_SNAPSHOT_SCHEMA_VERSION,
        region_id: "outer_forest".into(),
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
        .update_route("outer_forest", WorkerSlot::B, gen_b, false)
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
            .accept_worker_reply("outer_forest", WorkerSlot::A, 1)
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
        engine.deploy.ownership["outer_forest"].owner_slot,
        WorkerSlot::B
    );
    assert_eq!(recovered.len(), 2);

    // Forward-generation rollback from B -> A advances generation to 3 (NEVER reuses 1!).
    let rolled_gen = engine
        .deploy
        .rollback_region_forward("outer_forest", WorkerSlot::A, 5_300)
        .unwrap();
    assert_eq!(rolled_gen, 3);
}

#[test]
fn scenario_12_database_outage_fails_closed_without_phantom_mint() {
    let mut engine = new_test_engine();
    let (_, hunter) = setup_player(&mut engine, "db_out_u", "DbOutUser", 50, 1);
    engine.set_db_available(false);
    assert!(!engine.metrics_snapshot().readiness().ready);

    engine.characters.get_mut(&hunter).unwrap().region_id = "outer_forest".into();
    let kill_pos = KillPosition::new("outer_forest", 1_200, 800);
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

    // Wrong price_revision rejected cleanly.
    let err = engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            99,
            Uuid128::from_u128(801),
            2_000,
        )
        .expect_err("stale price revision must fail");
    assert!(matches!(
        err,
        BackendError::PriceRevisionMismatch {
            expected: 1,
            actual: 99
        }
    ));

    // Stage & publish revision 2 with updated shop price_revision = 2.
    let mut rev2 = engine.catalog().clone();
    rev2.revision = 2;
    rev2.shops
        .get_mut("frontier_trader")
        .unwrap()
        .price_revision = 2;
    let active_rev = engine
        .admin_publish_content(
            "admin_alex",
            AccountRole::Admin,
            rev2,
            "rebalance frontier herb price revision",
            Uuid128::from_u128(802),
            3_000,
        )
        .unwrap();
    assert_eq!(active_rev, 2);

    // Removing an item referenced in player inventory must be rejected!
    engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            2,
            Uuid128::from_u128(803),
            3_010,
        )
        .unwrap();
    let mut bad_rev3 = engine.catalog().clone();
    bad_rev3.revision = 3;
    bad_rev3.items.remove("healing_herb");
    assert!(
        engine
            .admin_publish_content(
                "admin_alex",
                AccountRole::Admin,
                bad_rev3,
                "attempt invalid removal",
                Uuid128::from_u128(804),
                3_020,
            )
            .is_err()
    );

    // Compatible rollback to revision 1 succeeds and is audited.
    let rolled = engine
        .admin_rollback_content(
            "admin_alex",
            AccountRole::Admin,
            1,
            "revert test price revision",
            Uuid128::from_u128(805),
            3_030,
        )
        .unwrap();
    assert_eq!(rolled, 1);
    assert!(engine.admin_audit_logs().len() >= 2);
    engine.reconcile_economy().expect("economy reconciled");
}

#[test]
fn scenario_14_combat_consumable_boundary_quests_events_social_mail_and_territories() {
    let mut engine = new_test_engine();
    let (acc_a, char_a) = setup_player(&mut engine, "hero_a", "HeroAlpha", 200, 1);
    let (acc_b, char_b) = setup_player(&mut engine, "hero_b", "HeroBeta", 50, 2);
    let cat = engine.catalog().clone();

    // 1. Two-phase consumable boundary: without healing_herb, ability fails & cooldown does NOT start!
    engine.characters.get_mut(&char_a).unwrap().current_hp = 60;
    assert!(
        engine
            .activate_ability(
                char_a,
                "field_herb_mend",
                None,
                Uuid128::from_u128(901),
                2_000
            )
            .is_err()
    );
    assert_eq!(engine.characters[&char_a].current_hp, 60);
    // Grant herb -> ability consumes 1 herb, heals +45 HP, and triggers cooldown.
    engine
        .inventories
        .get_mut(&char_a)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "healing_herb",
            1,
            Uuid128::from_u128(901_5),
            "test_seed",
            2_000,
        )
        .unwrap();
    let act = engine
        .activate_ability(
            char_a,
            "field_herb_mend",
            None,
            Uuid128::from_u128(902),
            2_001,
        )
        .unwrap();
    assert_eq!(act.healed_hp, 45);
    assert_eq!(
        engine.inventories[&char_a].count_available("healing_herb"),
        0
    );

    // 2. Quest engine across events + idempotent reward claim.
    engine
        .quests
        .accept(&cat, char_a, 1, "quest_frontier_scout", 2_100)
        .unwrap();
    engine.emit_domain_event(
        Uuid128::from_u128(903),
        "world",
        DomainEvent::RegionVisited {
            character_id: char_a,
            region_id: "outer_forest".into(),
        },
        2_101,
    );
    engine.emit_domain_event(
        Uuid128::from_u128(904),
        "world",
        DomainEvent::NpcInteracted {
            character_id: char_a,
            npc_id: "frontier_trader".into(),
        },
        2_102,
    );
    engine.emit_domain_event(
        Uuid128::from_u128(905),
        "world",
        DomainEvent::ItemDelivered {
            character_id: char_a,
            item_id: "wood".into(),
            qty: 2,
        },
        2_103,
    );
    assert_eq!(
        engine
            .quests
            .get(char_a, "quest_frontier_scout")
            .unwrap()
            .status,
        QuestStatus::Completed
    );
    engine
        .claim_quest_reward(
            char_a,
            "quest_frontier_scout",
            Uuid128::from_u128(906),
            2_104,
        )
        .unwrap();
    assert!(
        engine
            .claim_quest_reward(
                char_a,
                "quest_frontier_scout",
                Uuid128::from_u128(907),
                2_105
            )
            .is_err()
    );

    // 3. Scheduled world event occurrence + one-time claim.
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_200)
        .unwrap();
    engine
        .world_events
        .record_participation("ancestral_hunt", 1, char_a, 5, 2_210)
        .unwrap();
    engine
        .claim_world_event_reward(char_a, "ancestral_hunt", 1, Uuid128::from_u128(908), 2_220)
        .unwrap();
    assert!(
        engine
            .claim_world_event_reward(char_a, "ancestral_hunt", 1, Uuid128::from_u128(909), 2_221)
            .is_err()
    );

    // 4. Social: chat rate limit & mute, guild + experimental territory capture, escrow mail!
    engine
        .social
        .send_chat(acc_a, char_a, ChatChannel::Global, "Hello frontier!", 3_000)
        .unwrap();
    engine
        .admin_mute_account(
            "mod-1",
            AccountRole::Moderator,
            acc_b,
            9_000,
            "spam in global",
            Uuid128::from_u128(4_242),
            3_050,
        )
        .unwrap();
    assert!(
        engine
            .social
            .send_chat(acc_b, char_b, ChatChannel::Global, "Muted", 3_100)
            .is_err()
    );

    let guild_id = engine
        .social
        .create_guild(char_a, "Tupi Guardians", 3_200)
        .unwrap();
    engine
        .social
        .add_guild_member(guild_id, char_a, char_b)
        .unwrap();
    engine
        .social
        .set_guild_role(guild_id, char_a, char_b, GuildRole::Officer)
        .unwrap();
    engine
        .territories
        .open_contest_window("outer_forest_outpost", true, 10_000)
        .unwrap();
    let captured = engine
        .territories
        .contribute_capture(
            &cat,
            &engine.social,
            "outer_forest_outpost",
            guild_id,
            100,
            3_300,
        )
        .unwrap();
    assert!(captured);
    assert_eq!(
        engine.territories.territories["outer_forest_outpost"].owner_guild_id,
        Some(guild_id)
    );

    // Escrow mail with tokens + unique Besta Tupi obtained from quest!
    let quest_weapon = engine.inventories[&char_a]
        .slots
        .values()
        .find_map(|s| s.instance_id)
        .expect("quest rewarded besta_tupi");
    let mail_id = engine
        .send_mail(
            char_a,
            char_b,
            "Supply Drop",
            "Take this crossbow and coins.",
            40,
            Some(quest_weapon),
            86_400_000,
            Uuid128::from_u128(910),
            3_400,
        )
        .unwrap();
    // Reconcile while mail is in escrow!
    engine
        .reconcile_economy()
        .expect("reconciled while mail in escrow");
    engine
        .claim_mail_attachments(char_b, mail_id, Uuid128::from_u128(911), 3_500)
        .unwrap();
    assert_eq!(engine.ledger.balance(char_b).available, 90);
    assert_eq!(
        engine.items.get(quest_weapon).unwrap().owner_character_id,
        Some(char_b)
    );

    // 5. Personal storage round-trip + admin suspension & grant + Postcard & UDS wire framing!
    engine
        .inventories
        .get_mut(&char_b)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "wood",
            12,
            Uuid128::from_u128(911_5),
            "test_seed",
            3_550,
        )
        .unwrap();
    engine
        .storages
        .get_mut(&char_b)
        .unwrap()
        .deposit_stack(
            &cat,
            engine.inventories.get_mut(&char_b).unwrap(),
            "wood",
            12,
        )
        .unwrap();
    engine
        .storages
        .get_mut(&char_b)
        .unwrap()
        .withdraw_stack(
            &cat,
            engine.inventories.get_mut(&char_b).unwrap(),
            "wood",
            12,
        )
        .unwrap();
    assert_eq!(engine.inventories[&char_b].count_available("wood"), 12);

    engine
        .admin_grant_tokens(
            "admin_alex",
            AccountRole::Admin,
            char_b,
            25,
            "compensation ticket #42",
            Uuid128::from_u128(912),
            3_600,
        )
        .unwrap();
    engine
        .admin_set_account_suspension(
            "mod_ana",
            AccountRole::Moderator,
            acc_b,
            true,
            "spam violation",
            Uuid128::from_u128(913),
            3_700,
        )
        .unwrap();
    assert!(matches!(
        engine.login("hero_b", "StrongPass!2026", "ip_b", 3_800),
        Err(BackendError::AccountSuspended(_))
    ));

    // Postcard domain envelope + UDS frame round-trip and trailing-byte rejection.
    let env = DomainEnvelope {
        protocol_version: DOMAIN_PROTOCOL_VERSION,
        session_generation: 2,
        operation_id: Uuid128::from_u128(999),
        command: DomainCommand::NpcShopBuy {
            shop_id: "frontier_trader".into(),
            item_id: "healing_herb".into(),
            qty: 2,
            price_revision: 1,
        },
    };
    let mut encoded = encode_envelope(&env).unwrap();
    assert_eq!(decode_envelope(&encoded).unwrap(), env);
    encoded.push(0xAA);
    assert!(decode_envelope(&encoded).is_err());

    let uds = tbg_world_backend::gateway::UdsWorkerFrame {
        region_id: "capital".into(),
        owner_generation: 1,
        account_id: acc_a,
        session_generation: 2,
        payload: encode_envelope(&env).unwrap(),
    };
    assert_eq!(
        decode_uds_frame(&encode_uds_frame(&uds).unwrap()).unwrap(),
        uds
    );

    // Metrics exposition renders cleanly.
    let prom = engine.metrics_snapshot().render_prometheus();
    assert!(prom.contains("tbg_backend_economic_tx_total"));
    engine
        .reconcile_economy()
        .expect("final economy reconciliation");
}
