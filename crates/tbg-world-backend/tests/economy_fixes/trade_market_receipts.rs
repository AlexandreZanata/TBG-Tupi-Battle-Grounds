//! Idempotent `OperationId` receipts across trade sub-operations and `market_cancel_or_reclaim` (`BE008`, `BE009`, `BE012`).

//! an effect, and reconciliation stays green throughout.

use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::marketplace::ListingStatus;
use tbg_world_backend::trade::TradeState;

use crate::support::{engine, grant, player};

#[test]
fn trade_sub_operations_and_market_cancel_have_idempotent_receipts() {
    let mut engine = engine();
    let (_, alice) = player(&mut engine, "t_idem_a", 200, 1);
    let (_, bob) = player(&mut engine, "t_idem_b", 200, 2);
    let (_, carol) = player(&mut engine, "t_idem_c", 0, 3);
    let cat = engine.catalog().clone();
    let bow = grant(&mut engine, alice, "besta_tupi", 10);
    engine
        .inventories
        .get_mut(&alice)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "wood",
            10,
            Uuid128::from_u128(11),
            "test_seed",
            1_000,
        )
        .unwrap();

    // trade_request replay returns the exact same TradeId and conflicts on a different target.
    let op_req = Uuid128::from_u128(501);
    let tid = engine.trade_request(alice, bob, op_req, 2_000).unwrap();
    assert_eq!(
        engine.trade_request(alice, bob, op_req, 2_001).unwrap(),
        tid
    );
    assert_eq!(engine.trades.len(), 1);
    assert!(matches!(
        engine.trade_request(alice, carol, op_req, 2_002),
        Err(BackendError::IdempotencyConflict(_))
    ));

    // trade_accept replay succeeds without error even after transitioning to Active.
    let op_acc = Uuid128::from_u128(502);
    engine.trade_accept(tid, bob, op_acc, 2_003).unwrap();
    engine.trade_accept(tid, bob, op_acc, 2_004).unwrap();
    assert!(matches!(
        engine.trade_accept(tid, carol, op_acc, 2_005),
        Err(BackendError::IdempotencyConflict(_))
    ));

    // trade_set_tokens replay does not bump offer_revision twice or double-reserve tokens.
    let op_tok = Uuid128::from_u128(503);
    let rev1 = engine
        .trade_set_tokens(tid, bob, 40, op_tok, 2_006)
        .unwrap();
    assert_eq!(
        engine
            .trade_set_tokens(tid, bob, 40, op_tok, 2_007)
            .unwrap(),
        rev1
    );
    assert_eq!(engine.ledger.balance(bob).reserved, 40);
    assert!(matches!(
        engine.trade_set_tokens(tid, bob, 50, op_tok, 2_008),
        Err(BackendError::IdempotencyConflict(_))
    ));

    // trade_add_instance replay returns the same revision without failing on already-escrowed item.
    let op_inst = Uuid128::from_u128(504);
    let rev2 = engine
        .trade_add_instance(tid, alice, bow, op_inst, 2_009)
        .unwrap();
    assert_eq!(
        engine
            .trade_add_instance(tid, alice, bow, op_inst, 2_010)
            .unwrap(),
        rev2
    );

    // trade_add_stack replay does NOT reserve a second batch of wood!
    let op_stk = Uuid128::from_u128(505);
    let rev3 = engine
        .trade_add_stack(tid, alice, "wood", 4, op_stk, 2_011)
        .unwrap();
    assert_eq!(
        engine
            .trade_add_stack(tid, alice, "wood", 4, op_stk, 2_012)
            .unwrap(),
        rev3
    );
    assert_eq!(engine.inventories[&alice].count_available("wood"), 6);
    assert!(matches!(
        engine.trade_add_stack(tid, alice, "wood", 5, op_stk, 2_013),
        Err(BackendError::IdempotencyConflict(_))
    ));

    // trade_lock replay returns the stored TradeState.
    let op_lock = Uuid128::from_u128(506);
    assert_eq!(
        engine.trade_lock(tid, alice, op_lock, 2_014).unwrap(),
        TradeState::LockedA
    );
    assert_eq!(
        engine.trade_lock(tid, alice, op_lock, 2_015).unwrap(),
        TradeState::LockedA
    );

    // trade_cancel refuses non-participants and replays cleanly for a participant.
    assert!(matches!(
        engine.trade_cancel(tid, carol, Uuid128::from_u128(507), 2_016),
        Err(BackendError::PermissionDenied(_))
    ));
    let op_cancel = Uuid128::from_u128(508);
    assert_eq!(
        engine.trade_cancel(tid, alice, op_cancel, 2_017).unwrap(),
        TradeState::Cancelled
    );
    assert_eq!(
        engine.trade_cancel(tid, alice, op_cancel, 2_018).unwrap(),
        TradeState::Cancelled
    );
    assert_eq!(engine.inventories[&alice].count_available("wood"), 10);
    assert_eq!(engine.ledger.balance(bob).reserved, 0);

    // market_cancel_or_reclaim replays Cancelled and Reclaimed once without duplicating goods (BE012).
    let listing_active = engine
        .market_list_stack(alice, "wood", 6, 30, 60_000, Uuid128::from_u128(509), 2_020)
        .unwrap();
    let op_mcancel = Uuid128::from_u128(510);
    assert_eq!(
        engine
            .market_cancel_or_reclaim(alice, listing_active, op_mcancel, 2_021)
            .unwrap(),
        ListingStatus::Cancelled
    );
    assert_eq!(
        engine
            .market_cancel_or_reclaim(alice, listing_active, op_mcancel, 2_022)
            .unwrap(),
        ListingStatus::Cancelled
    );
    assert_eq!(engine.inventories[&alice].count_available("wood"), 10);

    let listing_exp = engine
        .market_list_stack(alice, "wood", 4, 25, 1_000, Uuid128::from_u128(511), 3_000)
        .unwrap();
    let op_reclaim = Uuid128::from_u128(512);
    assert_eq!(
        engine
            .market_cancel_or_reclaim(alice, listing_exp, op_reclaim, 5_000)
            .unwrap(),
        ListingStatus::Reclaimed
    );
    assert_eq!(
        engine
            .market_cancel_or_reclaim(alice, listing_exp, op_reclaim, 5_001)
            .unwrap(),
        ListingStatus::Reclaimed
    );
    assert!(matches!(
        engine.market_cancel_or_reclaim(alice, listing_active, op_reclaim, 5_002),
        Err(BackendError::IdempotencyConflict(_))
    ));
    assert!(matches!(
        engine.market_cancel_or_reclaim(alice, listing_exp, Uuid128::from_u128(513), 5_003),
        Err(BackendError::InvalidState(_))
    ));
    assert_eq!(engine.inventories[&alice].count_available("wood"), 10);
    engine.reconcile_economy().unwrap();
}
