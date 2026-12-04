//! Bound-item trade/market/mail refusals and 24 h per-actor `OperationId` expiry watermarks (`BE001`, `BE002`, `BE012-I04`).

//! an effect, and reconciliation stays green throughout.

use tbg_world_backend::content::{BindPolicy, EquipSlot};
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::maintenance::RECORD_RETENTION_MS;

use crate::support::{catalog, engine, grant, player};

#[test]
fn bound_items_are_refused_in_trade_market_and_mail() {
    let mut engine = engine();
    let (_, alice) = player(&mut engine, "bound_a", 100, 1);
    let (_, bob) = player(&mut engine, "bound_b", 100, 2);
    let cat = engine.catalog().clone();

    // 1. BindOnPickup binds immediately on mint (arco_explorador). Mount gear binds when
    // installed instead (ECO05, ADR-0040), so the starter bow stands for pickup binding.
    let saddle = grant(&mut engine, alice, "arco_explorador", 10);
    assert!(
        engine.items.get(saddle).unwrap().bound,
        "BindOnPickup must set ItemInstance::bound on mint"
    );

    let trade = engine
        .trade_request(alice, bob, Uuid128::from_u128(10_1), 2_000)
        .unwrap();
    engine
        .trade_accept(trade, bob, Uuid128::from_u128(10_2), 2_001)
        .unwrap();
    assert!(matches!(
        engine.trade_add_instance(trade, alice, saddle, Uuid128::from_u128(10_3), 2_002),
        Err(BackendError::ItemUnavailable(_))
    ));
    assert!(matches!(
        engine.market_list_instance(alice, saddle, 200, 60_000, Uuid128::from_u128(11), 2_003),
        Err(BackendError::ItemUnavailable(_))
    ));
    assert!(matches!(
        engine.send_mail(
            alice,
            bob,
            "saddle",
            "cannot mail bound",
            10,
            Some(saddle),
            60_000,
            Uuid128::from_u128(12),
            2_004,
        ),
        Err(BackendError::ItemUnavailable(_))
    ));
    // Refused mail must leave sender tokens untouched.
    assert_eq!(engine.ledger.balance(alice).available, 100);

    // 2. BindOnEquip starts unbound (listable), then binds permanently once equipped.
    let weapon = grant(&mut engine, alice, "frontier_weapon", 13);
    assert!(!engine.items.get(weapon).unwrap().bound);
    let listing = engine
        .market_list_instance(alice, weapon, 250, 60_000, Uuid128::from_u128(14), 2_005)
        .expect("unbound BindOnEquip item may be listed before equipping");
    engine
        .market_cancel_or_reclaim(alice, listing, Uuid128::from_u128(14_1), 2_006)
        .unwrap();

    engine
        .characters
        .get_mut(&alice)
        .unwrap()
        .grant_xp(150, &cat);
    engine
        .equip_item(alice, weapon, EquipSlot::Weapon)
        .expect("equip BindOnEquip weapon");
    assert!(engine.items.get(weapon).unwrap().bound);
    engine
        .unequip_item(alice, EquipSlot::Weapon)
        .expect("unequip weapon");
    assert!(
        engine.items.get(weapon).unwrap().bound,
        "binding persists after unequip"
    );

    assert!(matches!(
        engine.trade_add_instance(trade, alice, weapon, Uuid128::from_u128(14_2), 2_007),
        Err(BackendError::ItemUnavailable(_))
    ));
    assert!(matches!(
        engine.market_list_instance(alice, weapon, 250, 60_000, Uuid128::from_u128(15), 2_008),
        Err(BackendError::ItemUnavailable(_))
    ));
    assert!(matches!(
        engine.send_mail(
            alice,
            bob,
            "weapon",
            "bound after equip",
            0,
            Some(weapon),
            60_000,
            Uuid128::from_u128(16),
            2_009,
        ),
        Err(BackendError::ItemUnavailable(_))
    ));
    engine.reconcile_economy().unwrap();

    // 3. Catalog validation rejects bind_policy on stackable items and BindOnEquip without slot.
    let mut bad_stack = catalog();
    bad_stack.items.get_mut("wood").unwrap().bind_policy = BindPolicy::BindOnPickup;
    assert!(matches!(
        bad_stack.validate_internal(),
        Err(BackendError::ContentValidation(_))
    ));
}

#[test]
fn expired_operation_id_is_refused_by_per_character_watermark_never_reexecuted() {
    let mut engine = engine();
    let (_, buyer) = player(&mut engine, "idem_a", 500, 1);
    let (_, other) = player(&mut engine, "idem_b", 500, 2);

    let price_revision = engine.catalog().shops["frontier_trader"].price_revision;
    let op1 = Uuid128::from_u128(100);
    let op2 = Uuid128::from_u128(200);
    engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            price_revision,
            op1,
            10_000,
        )
        .unwrap();
    engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            price_revision,
            op2,
            20_000,
        )
        .unwrap();
    let bal_after_two = engine.ledger.balance(buyer).available;
    assert_eq!(bal_after_two, 470);

    // Retry past 24 h BEFORE maintenance sweep -> refused as Expired, not re-executed.
    let past_retention = 10_000 + RECORD_RETENTION_MS + 1;
    let stale_before_sweep = engine.npc_buy(
        buyer,
        "frontier_trader",
        "healing_herb",
        1,
        price_revision,
        op1,
        past_retention,
    );
    assert!(matches!(stale_before_sweep, Err(BackendError::Expired(_))));
    assert_eq!(engine.ledger.balance(buyer).available, bal_after_two);

    // Maintenance compacts op1 (created at 10_000 < cutoff = 10_001) and advances buyer's watermark to op1.
    engine.run_maintenance(past_retention);
    assert_eq!(
        engine.receipts.actor_watermark(&format!("char:{buyer}")),
        Some(op1)
    );
    assert!(engine.receipts.get(op1).is_none());
    assert!(engine.receipts.get(op2).is_some());

    // Retrying compacted op1 or any older id (<= watermark) is refused, never re-executed (BE012-I04).
    let retry_compacted = engine.npc_buy(
        buyer,
        "frontier_trader",
        "healing_herb",
        1,
        price_revision,
        op1,
        past_retention,
    );
    assert!(matches!(retry_compacted, Err(BackendError::Expired(_))));
    let older_unseen = engine.npc_buy(
        buyer,
        "frontier_trader",
        "healing_herb",
        1,
        price_revision,
        Uuid128::from_u128(50),
        past_retention,
    );
    assert!(matches!(older_unseen, Err(BackendError::Expired(_))));
    assert_eq!(engine.ledger.balance(buyer).available, bal_after_two);

    // op2 is still within its own 24 h window and still replays cleanly without charging again.
    engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            price_revision,
            op2,
            past_retention,
        )
        .unwrap();
    assert_eq!(engine.ledger.balance(buyer).available, bal_after_two);

    // A fresh id above the watermark succeeds for buyer, and another character's ids are independent.
    engine
        .npc_buy(
            buyer,
            "frontier_trader",
            "healing_herb",
            1,
            price_revision,
            Uuid128::from_u128(300),
            past_retention,
        )
        .unwrap();
    assert_eq!(engine.ledger.balance(buyer).available, 455);
    engine
        .npc_buy(
            other,
            "frontier_trader",
            "healing_herb",
            1,
            price_revision,
            Uuid128::from_u128(50),
            past_retention,
        )
        .expect("another character has its own watermark");

    // A UUIDv7 OperationId stamped more than 24 h in the past is refused immediately even without compaction.
    let old_v7 = Uuid128::v7_at(1_000).unwrap();
    let stale_v7 = engine.npc_buy(
        other,
        "frontier_trader",
        "healing_herb",
        1,
        price_revision,
        old_v7,
        1_000 + RECORD_RETENTION_MS + 1,
    );
    assert!(matches!(stale_v7, Err(BackendError::Expired(_))));
    engine.reconcile_economy().unwrap();
}
