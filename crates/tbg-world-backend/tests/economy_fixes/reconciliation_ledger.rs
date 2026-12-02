//! Expanded economy reconciliation checks and bounded checkpointed ledger/item transaction logs (`BE002`, `BE003`, `BE005`).

//! an effect, and reconciliation stays green throughout.

use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::items::ItemLocation;

use crate::support::{engine, grant, player};

#[test]
fn reconciliation_detects_stack_drift_reserve_mismatch_container_bounds_and_location_drift() {
    // 1. Stackable conservation catches unrecorded phantom stack mints.
    let mut e_stack = engine();
    let (_, a) = player(&mut e_stack, "rec_a", 0, 1);
    let cat = e_stack.catalog().clone();
    e_stack
        .inventories
        .get_mut(&a)
        .unwrap()
        .add_stack(&cat, "wood", 5)
        .unwrap();
    assert!(matches!(
        e_stack.reconcile_economy(),
        Err(BackendError::EconomyInvariantViolation(m)) if m.contains("stackable item conservation")
    ));

    // 2. reserved_qty must match open trade stack offers in both directions.
    let mut e_res = engine();
    let (_, a) = player(&mut e_res, "res_a", 0, 1);
    let (_, b) = player(&mut e_res, "res_b", 0, 2);
    let cat = e_res.catalog().clone();
    e_res
        .inventories
        .get_mut(&a)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut e_res.items,
            "wood",
            10,
            Uuid128::from_u128(10),
            "seed",
            1_000,
        )
        .unwrap();
    let tid = e_res
        .trade_request(a, b, Uuid128::from_u128(11), 2_000)
        .unwrap();
    e_res
        .trade_accept(tid, b, Uuid128::from_u128(12), 2_001)
        .unwrap();
    e_res
        .trade_add_stack(tid, a, "wood", 4, Uuid128::from_u128(13), 2_002)
        .unwrap();
    let ok = e_res.reconcile_economy().unwrap();
    assert_eq!(ok.total_trade_reserved_stacks, 4);
    // Corrupt reserved_qty on inventory without updating trade -> detected.
    e_res
        .inventories
        .get_mut(&a)
        .unwrap()
        .slots
        .values_mut()
        .next()
        .unwrap()
        .reserved_qty = 5;
    assert!(matches!(
        e_res.reconcile_economy(),
        Err(BackendError::EconomyInvariantViolation(m)) if m.contains("reserved stack mismatch")
    ));

    // 3. Storage stack bounds and pending reward box validation.
    let mut e_store = engine();
    let (_, a) = player(&mut e_store, "st_a", 0, 1);
    let cat = e_store.catalog().clone();
    e_store
        .inventories
        .get_mut(&a)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut e_store.items,
            "wood",
            10,
            Uuid128::from_u128(20),
            "seed",
            1_000,
        )
        .unwrap();
    let inv = e_store.inventories.get_mut(&a).unwrap();
    e_store
        .storages
        .get_mut(&a)
        .unwrap()
        .deposit_stack(&cat, inv, "wood", 10)
        .unwrap();
    e_store.reconcile_economy().unwrap();
    // Exceed max_stack in storage -> caught.
    e_store
        .storages
        .get_mut(&a)
        .unwrap()
        .slots
        .values_mut()
        .next()
        .unwrap()
        .quantity = 999;
    assert!(matches!(
        e_store.reconcile_economy(),
        Err(BackendError::EconomyInvariantViolation(m)) if m.contains("invalid storage stack")
    ));

    // Pending reward box invalid stack entry (quantity == 0) -> caught.
    let mut e_pend = engine();
    let (_, a) = player(&mut e_pend, "pd_a", 0, 1);
    e_pend
        .inventories
        .get_mut(&a)
        .unwrap()
        .pending_rewards
        .push(tbg_world_backend::inventory::PendingRewardEntry {
            reward_id: Uuid128::from_u128(30),
            source_operation_id: Uuid128::from_u128(31),
            item_id: "wood".into(),
            quantity: 0,
            instance_id: None,
            created_at_ms: 1_000,
        });
    assert!(matches!(
        e_pend.reconcile_economy(),
        Err(BackendError::EconomyInvariantViolation(m)) if m.contains("invalid stack pending reward")
    ));

    // 4. Unique instance location drift (same occurrence count = 1, wrong slot index) -> caught!
    let mut e_loc = engine();
    let (_, a) = player(&mut e_loc, "loc_a", 0, 1);
    let bow = grant(&mut e_loc, a, "besta_tupi", 40);
    e_loc.reconcile_economy().unwrap();
    e_loc.items.get_mut(bow).unwrap().location = ItemLocation::Inventory {
        character_id: a,
        slot: 29,
    };
    assert!(matches!(
        e_loc.reconcile_economy(),
        Err(BackendError::EconomyInvariantViolation(m)) if m.contains("location drift")
    ));
}

#[test]
fn ledger_and_item_transaction_logs_stay_bounded_and_reconcile_through_checkpoints() {
    use tbg_world_backend::items::MAX_IN_MEMORY_ITEM_TX;
    use tbg_world_backend::ledger::MAX_IN_MEMORY_LEDGER_TX;

    let mut engine = engine();
    let (_, buyer) = player(&mut engine, "cap_buyer", 10_000, 1);
    let (_, seller) = player(&mut engine, "cap_seller", 0, 2);

    let price_revision = engine.catalog().shops["frontier_trader"].price_revision;
    // Tight cap exercises compaction across NPC buy/sell, market sale + fee, and mail escrow.
    engine.ledger.set_max_retained_transactions(8);
    engine.items.set_max_retained_transactions(8);

    let mut op = 1_000u128;
    for i in 0..30u64 {
        op += 1;
        engine
            .npc_buy(
                buyer,
                "frontier_trader",
                "healing_herb",
                1,
                price_revision,
                Uuid128::from_u128(op),
                2_000 + i * 10,
            )
            .unwrap();
        op += 1;
        engine
            .npc_sell_stack(
                buyer,
                "frontier_trader",
                "healing_herb",
                1,
                price_revision,
                Uuid128::from_u128(op),
                2_000 + i * 10 + 1,
            )
            .unwrap();
    }
    // Also exercise market fee sink + mail escrow after checkpointing.
    op += 1;
    engine
        .ledger
        .credit_from_mint(seller, 100, Uuid128::from_u128(op), "seed", 3_001)
        .unwrap();
    op += 1;
    engine
        .npc_buy(
            seller,
            "frontier_trader",
            "healing_herb",
            2,
            price_revision,
            Uuid128::from_u128(op),
            3_002,
        )
        .unwrap();
    op += 1;
    let listing = engine
        .market_list_stack(
            seller,
            "healing_herb",
            2,
            40,
            60_000,
            Uuid128::from_u128(op),
            3_003,
        )
        .unwrap();
    op += 1;
    engine
        .market_buy(buyer, listing, Uuid128::from_u128(op), 3_004)
        .unwrap();
    op += 1;
    engine
        .send_mail(
            buyer,
            seller,
            "escrow",
            "tokens in escrow",
            25,
            None,
            60_000,
            Uuid128::from_u128(op),
            3_005,
        )
        .unwrap();

    assert!(engine.ledger.retained_transaction_count() <= 8);
    assert!(engine.ledger.compacted_transaction_count() >= 50);
    assert!(engine.items.retained_transaction_count() <= 8);
    assert!(engine.items.compacted_transaction_count() >= 50);

    let recon = engine
        .reconcile_economy()
        .expect("reconciliation must hold across compacted checkpoints");
    assert_eq!(recon.ledger.external_escrow, 25);
    assert_eq!(recon.ledger.total_fee_sink, 2); // 5% of 40
    assert_eq!(
        recon.ledger.transaction_count,
        engine.ledger.compacted_transaction_count() + engine.ledger.retained_transaction_count()
    );

    // Default ceiling (10,000) also enforces hard memory bounds without manual tuning.
    let mut big = crate::support::engine();
    let (_, c) = player(&mut big, "big_c", 0, 1);
    for i in 0..(MAX_IN_MEMORY_LEDGER_TX as u128 + 20) {
        big.ledger
            .credit_from_mint(c, 1, Uuid128::from_u128(100_000 + i), "tick", 5_000)
            .unwrap();
        big.items.record_tx(
            Uuid128::from_u128(200_000 + i),
            Some(c),
            "wood",
            None,
            1,
            "mint",
            5_000,
        );
        big.items.record_tx(
            Uuid128::from_u128(300_000 + i),
            Some(c),
            "wood",
            None,
            -1,
            "burn",
            5_000,
        );
    }
    assert_eq!(
        big.ledger.retained_transaction_count(),
        MAX_IN_MEMORY_LEDGER_TX
    );
    assert_eq!(big.ledger.compacted_transaction_count(), 20);
    assert_eq!(
        big.items.retained_transaction_count(),
        MAX_IN_MEMORY_ITEM_TX
    );
    assert!(big.items.compacted_transaction_count() > 0);
    let big_recon = big.reconcile_economy().unwrap();
    assert_eq!(
        big_recon.ledger.total_circulating,
        (MAX_IN_MEMORY_LEDGER_TX + 20) as i64
    );

    // Even after compaction, an unrecorded phantom stack add is still caught!
    let cat = big.catalog().clone();
    big.inventories
        .get_mut(&c)
        .unwrap()
        .add_stack(&cat, "wood", 1)
        .unwrap();
    assert!(matches!(
        big.reconcile_economy(),
        Err(BackendError::EconomyInvariantViolation(_))
    ));
}
