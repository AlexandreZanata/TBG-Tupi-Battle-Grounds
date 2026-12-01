//! Regression tests for the economy audit: no duplication, no value created
//! or lost by a partial failure, escrow always returns, replays never repeat
//! an effect, and reconciliation stays green throughout.

use std::path::PathBuf;

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::{BackendCatalog, BindPolicy, EquipSlot};
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{SeededRng, Uuid128};
use tbg_world_backend::items::ItemLocation;
use tbg_world_backend::loot::{KillPosition, KillRewardKey};
use tbg_world_backend::maintenance::RECORD_RETENTION_MS;
use tbg_world_backend::marketplace::ListingStatus;
use tbg_world_backend::trade::TradeState;

fn catalog() -> BackendCatalog {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    BackendCatalog::load_from_dir(&root).expect("backend catalog loads")
}

fn engine() -> BackendEngine {
    BackendEngine::new(1, catalog(), AuthConfig::fast_test(), 1_000)
}

fn player(engine: &mut BackendEngine, name: &str, tokens: i64, seed: u128) -> (u64, u64) {
    let account = engine
        .accounts
        .register(
            name,
            None,
            "StrongPass!2026",
            AccountRole::Player,
            name,
            1_000,
        )
        .unwrap();
    let character = engine.create_character(account, name, "capital").unwrap();
    if let Some(profile) = engine.characters.get_mut(&character) {
        profile.x_cm = 1_200;
        profile.z_cm = 800;
    }
    if tokens > 0 {
        engine
            .ledger
            .credit_from_mint(character, tokens, Uuid128::from_u128(seed), "seed", 1_000)
            .unwrap();
    }
    (account, character)
}

/// Mint one unique item straight into a character's inventory.
fn grant(engine: &mut BackendEngine, character: u64, item: &str, seed: u128) -> Uuid128 {
    let cat = engine.catalog().clone();
    let inventory = engine.inventories.get_mut(&character).unwrap();
    let before: Vec<_> = inventory
        .slots
        .values()
        .filter_map(|s| s.instance_id)
        .collect();
    inventory
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            item,
            1,
            Uuid128::from_u128(seed),
            "grant",
            1_000,
        )
        .unwrap();
    inventory
        .slots
        .values()
        .filter_map(|s| s.instance_id)
        .find(|id| !before.contains(id))
        .expect("a new instance in the inventory")
}

/// Fill every free inventory slot with unique items.
fn fill_slots(engine: &mut BackendEngine, character: u64, seed: u128) {
    let mut n = 0;
    while engine.inventories[&character].free_slot_index().is_some() {
        grant(engine, character, "frontier_weapon", seed + n);
        n += 1;
    }
}

/// Fill the pending box too (deliveries spill there once slots are full).
fn fill_pending(engine: &mut BackendEngine, character: u64, seed: u128) {
    let cat = engine.catalog().clone();
    let inventory = engine.inventories.get_mut(&character).unwrap();
    let mut n = 0;
    while inventory.can_fit_pending(1) {
        inventory
            .deliver_reward_item(
                &cat,
                &mut engine.items,
                "frontier_weapon",
                1,
                Uuid128::from_u128(seed + n),
                "fill",
                1_000,
            )
            .unwrap();
        n += 1;
    }
}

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
    let sale = engine.npc_sell_stack(
        seller,
        "frontier_trader",
        "besta_tupi",
        1,
        1,
        Uuid128::from_u128(3),
        2_000,
    );
    assert!(sale.is_err(), "selling a unique item as a stack is refused");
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
fn mail_with_a_bad_attachment_keeps_the_tokens() {
    let mut engine = engine();
    let (_, sender) = player(&mut engine, "mailer_a", 100, 1);
    let (_, recipient) = player(&mut engine, "mailer_b", 0, 2);
    let bogus = Uuid128::from_u128(0xdead);
    let sent = engine.send_mail(
        sender,
        recipient,
        "gift",
        "",
        100,
        Some(bogus),
        60_000,
        Uuid128::from_u128(3),
        2_000,
    );
    assert!(sent.is_err());
    assert_eq!(engine.ledger.balance(sender).available, 100);
    engine.reconcile_economy().unwrap();
}

#[test]
fn expired_mail_returns_tokens_and_item_to_the_sender_once() {
    let mut engine = engine();
    let (_, sender) = player(&mut engine, "refund_a", 80, 1);
    let (_, recipient) = player(&mut engine, "refund_b", 0, 2);
    let charm = grant(&mut engine, sender, "bone_amulet", 3);
    let mail = engine
        .send_mail(
            sender,
            recipient,
            "late",
            "",
            50,
            Some(charm),
            1_000,
            Uuid128::from_u128(4),
            2_000,
        )
        .unwrap();
    assert_eq!(engine.ledger.balance(sender).available, 30);
    assert!(
        engine
            .refund_expired_mail(mail, Uuid128::from_u128(5), 2_500)
            .is_err(),
        "not expired yet"
    );
    assert_eq!(engine.expired_unsettled_mail(3_000), vec![mail]);
    engine
        .refund_expired_mail(mail, Uuid128::from_u128(6), 3_000)
        .unwrap();
    engine
        .refund_expired_mail(mail, Uuid128::from_u128(6), 3_001)
        .unwrap();
    assert!(
        engine
            .refund_expired_mail(mail, Uuid128::from_u128(7), 3_002)
            .is_err()
    );
    assert_eq!(engine.ledger.balance(sender).available, 80);
    assert!(matches!(
        engine.items.get(charm).unwrap().location,
        ItemLocation::Inventory { character_id, .. } if character_id == sender
    ));
    assert!(
        engine
            .claim_mail_attachments(recipient, mail, Uuid128::from_u128(8), 3_003)
            .is_err()
    );
    engine.reconcile_economy().unwrap();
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

#[test]
fn an_event_claim_that_cannot_deliver_changes_nothing() {
    let mut engine = engine();
    let (_, hero) = player(&mut engine, "eventful", 0, 1);
    let cat = engine.catalog().clone();
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_200)
        .unwrap();
    engine
        .world_events
        .record_participation("ancestral_hunt", 1, hero, 5, 2_210)
        .unwrap();
    fill_slots(&mut engine, hero, 100);
    fill_pending(&mut engine, hero, 500);
    let full =
        engine.claim_world_event_reward(hero, "ancestral_hunt", 1, Uuid128::from_u128(7), 2_220);
    assert!(matches!(full, Err(BackendError::PendingRewardsFull)));
    assert_eq!(
        engine.ledger.balance(hero).available,
        0,
        "no tokens before the items fit"
    );
    // Scheduling the occurrence again keeps it as it was.
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_230)
        .unwrap();
    // Free one slot: the claim now succeeds, once.
    let first = engine.inventories[&hero]
        .slots
        .values()
        .find_map(|s| s.instance_id)
        .unwrap();
    engine
        .inventories
        .get_mut(&hero)
        .unwrap()
        .remove_instance(first)
        .unwrap();
    engine
        .items
        .move_instance(first, Some(hero), ItemLocation::Destroyed)
        .unwrap();
    engine
        .claim_world_event_reward(hero, "ancestral_hunt", 1, Uuid128::from_u128(8), 2_240)
        .unwrap();
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_250)
        .unwrap();
    assert!(
        engine
            .claim_world_event_reward(hero, "ancestral_hunt", 1, Uuid128::from_u128(9), 2_260)
            .is_err(),
        "rescheduling never reopens a claimed reward"
    );
}

#[test]
fn a_kill_reward_lands_whole_or_not_at_all() {
    for seed in 0..20u64 {
        let mut engine = engine();
        let (_, hunter) = player(&mut engine, "hunter", 0, 1);
        engine.characters.get_mut(&hunter).unwrap().region_id = "outer_forest".into();
        let kill_pos = KillPosition::new("outer_forest", 1_200, 800);
        fill_slots(&mut engine, hunter, 100);
        // One slot free, the pending box full: multi-drop loot must not half-land.
        let first = engine.inventories[&hunter]
            .slots
            .values()
            .find_map(|s| s.instance_id)
            .unwrap();
        engine
            .inventories
            .get_mut(&hunter)
            .unwrap()
            .remove_instance(first)
            .unwrap();
        engine
            .items
            .move_instance(first, Some(hunter), ItemLocation::Destroyed)
            .unwrap();
        fill_pending(&mut engine, hunter, 500);
        let before = engine.inventories[&hunter].slots.len();
        let key = KillRewardKey {
            world_id: 1,
            region_run_id: Uuid128::from_u128(9),
            spawn_ordinal: seed + 1,
        };
        let mut rng = SeededRng::new(seed);
        let outcome = engine.settle_creature_kill_reward(
            hunter,
            "toxodon_ancestral",
            &kill_pos,
            key,
            &mut rng,
            Uuid128::from_u128(1_000 + u128::from(seed)),
            3_000,
        );
        if outcome.is_err() {
            assert_eq!(
                engine.inventories[&hunter].slots.len(),
                before,
                "seed {seed}: no partial drop"
            );
            assert_eq!(
                engine.ledger.balance(hunter).available,
                0,
                "seed {seed}: no partial tokens"
            );
        }
        engine.reconcile_economy().unwrap();
    }
}

#[test]
fn admin_replays_and_content_rights() {
    let mut engine = engine();
    let (account, _) = player(&mut engine, "suspect", 0, 1);
    let op = Uuid128::from_u128(77);
    let first = engine
        .admin_set_account_suspension(
            "op-1",
            AccountRole::Moderator,
            account,
            true,
            "spam reports",
            op,
            2_000,
        )
        .unwrap();
    let generation = engine
        .accounts
        .get_account(account)
        .unwrap()
        .session_generation;
    let again = engine
        .admin_set_account_suspension(
            "op-1",
            AccountRole::Moderator,
            account,
            true,
            "spam reports",
            op,
            2_001,
        )
        .unwrap();
    assert_eq!(first, again, "a replay returns the same audit entry");
    assert_eq!(
        engine
            .accounts
            .get_account(account)
            .unwrap()
            .session_generation,
        generation
    );
    let catalog = engine.catalog().clone();
    let publish = engine.admin_publish_content(
        "mod-1",
        AccountRole::Moderator,
        catalog,
        "refresh content",
        Uuid128::from_u128(78),
        2_002,
    );
    assert!(matches!(publish, Err(BackendError::PermissionDenied(_))));
}

#[test]
fn bound_items_are_refused_in_trade_market_and_mail() {
    let mut engine = engine();
    let (_, alice) = player(&mut engine, "bound_a", 100, 1);
    let (_, bob) = player(&mut engine, "bound_b", 100, 2);
    let cat = engine.catalog().clone();

    // 1. BindOnPickup binds immediately on mint (reinforced_saddle).
    let saddle = grant(&mut engine, alice, "reinforced_saddle", 10);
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

    let op1 = Uuid128::from_u128(100);
    let op2 = Uuid128::from_u128(200);
    engine
        .npc_buy(buyer, "frontier_trader", "healing_herb", 1, 1, op1, 10_000)
        .unwrap();
    engine
        .npc_buy(buyer, "frontier_trader", "healing_herb", 1, 1, op2, 20_000)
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
        1,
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
        1,
        op1,
        past_retention,
    );
    assert!(matches!(retry_compacted, Err(BackendError::Expired(_))));
    let older_unseen = engine.npc_buy(
        buyer,
        "frontier_trader",
        "healing_herb",
        1,
        1,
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
            1,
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
            1,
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
            1,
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
        1,
        old_v7,
        1_000 + RECORD_RETENTION_MS + 1,
    );
    assert!(matches!(stale_v7, Err(BackendError::Expired(_))));
    engine.reconcile_economy().unwrap();
}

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
                1,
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
                1,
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
            1,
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
    let mut big = self::engine();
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
