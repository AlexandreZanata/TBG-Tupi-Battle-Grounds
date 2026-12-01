//! Content cross-validation, marketplace races, trade escrow, and listing expiry (`BE001`, `BE008`, `BE009`).

use std::fs;

use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::items::ItemLocation;
use tbg_world_backend::marketplace::MarketSearchQuery;
use tbg_world_backend::trade::TradeState;

use crate::support::{load_catalog, new_test_engine, repo_root, setup_player};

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
