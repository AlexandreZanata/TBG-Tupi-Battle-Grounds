//! Marketplace reclaim, unique stack-path isolation, trade rollback, and expired listing buys (`BE008`, `BE009`).

//! an effect, and reconciliation stays green throughout.

use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::items::ItemLocation;

use crate::support::{engine, fill_slots, grant, player};

#[test]
fn an_expired_listing_is_reclaimed_exactly_once() {
    let mut engine = engine();
    let (_, seller) = player(&mut engine, "reclaimer", 0, 1);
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
            Uuid128::from_u128(1_5),
            "test_seed",
            1_000,
        )
        .unwrap();
    let listing = engine
        .market_list_stack(seller, "wood", 10, 50, 5_000, Uuid128::from_u128(2), 10_000)
        .unwrap();
    engine
        .market_cancel_or_reclaim(seller, listing, Uuid128::from_u128(3), 20_000)
        .unwrap();
    assert_eq!(engine.inventories[&seller].count_available("wood"), 10);
    assert!(
        engine
            .market_cancel_or_reclaim(seller, listing, Uuid128::from_u128(4), 20_001)
            .is_err()
    );
    assert_eq!(
        engine.inventories[&seller].count_available("wood"),
        10,
        "no duplicate"
    );
    engine.reconcile_economy().unwrap();
}

#[test]
fn unique_items_never_move_through_stack_paths() {
    let mut engine = engine();
    let (_, seller) = player(&mut engine, "stacker", 0, 1);
    let weapon = grant(&mut engine, seller, "besta_tupi", 2);
    let price_revision = engine.catalog().shops["frontier_trader"].price_revision;
    let sale = engine.npc_sell_stack(
        seller,
        "frontier_trader",
        "besta_tupi",
        1,
        price_revision,
        Uuid128::from_u128(3),
        2_000,
    );
    assert!(matches!(sale, Err(BackendError::InvalidInput(reason)) if reason.contains("unique")));
    assert_eq!(
        engine.ledger.balance(seller).available,
        0,
        "no tokens minted"
    );
    let listing = engine.market_list_stack(
        seller,
        "besta_tupi",
        1,
        10,
        60_000,
        Uuid128::from_u128(4),
        2_001,
    );
    assert!(
        listing.is_err(),
        "listing a unique item as a stack is refused"
    );
    assert!(matches!(
        engine.items.get(weapon).unwrap().location,
        ItemLocation::Inventory { character_id, .. } if character_id == seller
    ));
    engine.reconcile_economy().unwrap();
}

#[test]
fn a_cancelled_trade_returns_items_even_into_a_full_inventory() {
    let mut engine = engine();
    let (_, a) = player(&mut engine, "trader_a", 0, 1);
    let (_, b) = player(&mut engine, "trader_b", 100, 2);
    let sword = grant(&mut engine, a, "besta_tupi", 3);
    let trade = engine
        .trade_request(a, b, Uuid128::from_u128(4), 2_000)
        .unwrap();
    engine
        .trade_accept(trade, b, Uuid128::from_u128(5), 2_001)
        .unwrap();
    engine
        .trade_set_tokens(trade, b, 100, Uuid128::from_u128(6), 2_002)
        .unwrap();
    engine
        .trade_add_instance(trade, a, sword, Uuid128::from_u128(7), 2_003)
        .unwrap();
    // The slot the sword left is taken before the trade is cancelled.
    fill_slots(&mut engine, a, 100);
    engine
        .trade_cancel_or_disconnect(trade, false, Uuid128::from_u128(8), 2_004)
        .unwrap();
    assert_eq!(engine.ledger.balance(b).available, 100);
    assert_eq!(engine.ledger.balance(b).reserved, 0);
    assert!(matches!(
        engine.items.get(sword).unwrap().location,
        ItemLocation::PendingReward { character_id, .. } if character_id == a
    ));
    engine.reconcile_economy().unwrap();
}

#[test]
fn a_stack_cannot_be_added_to_a_trade_that_is_not_open() {
    let mut engine = engine();
    let (_, a) = player(&mut engine, "early_a", 0, 1);
    let (_, b) = player(&mut engine, "early_b", 0, 2);
    let cat = engine.catalog().clone();
    engine
        .inventories
        .get_mut(&a)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "wood",
            5,
            Uuid128::from_u128(2_5),
            "test_seed",
            1_000,
        )
        .unwrap();
    let trade = engine
        .trade_request(a, b, Uuid128::from_u128(3), 2_000)
        .unwrap();
    // Still Requested: nothing may be reserved yet.
    assert!(
        engine
            .trade_add_stack(trade, a, "wood", 5, Uuid128::from_u128(4), 2_001)
            .is_err()
    );
    assert_eq!(engine.inventories[&a].count_available("wood"), 5);
}

#[test]
fn a_failed_buy_of_an_expired_listing_keeps_reconciliation_green() {
    let mut engine = engine();
    let (_, seller) = player(&mut engine, "ttl_seller", 0, 1);
    let (_, buyer) = player(&mut engine, "ttl_buyer", 500, 2);
    let weapon = grant(&mut engine, seller, "besta_tupi", 3);
    let listing = engine
        .market_list_instance(seller, weapon, 100, 1, Uuid128::from_u128(4), 2_000)
        .unwrap();
    assert!(
        engine
            .market_buy(buyer, listing, Uuid128::from_u128(5), 2_010)
            .is_err()
    );
    engine.reconcile_economy().unwrap();
    engine
        .market_cancel_or_reclaim(seller, listing, Uuid128::from_u128(6), 2_020)
        .unwrap();
    engine.reconcile_economy().unwrap();
}
