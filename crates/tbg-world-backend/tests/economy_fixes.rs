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
        .add_stack(&cat, "wood", 10)
        .unwrap();
    let listing = engine
        .market_list_stack(seller, "wood", 10, 50, 5_000, Uuid128::from_u128(2), 10_000)
        .unwrap();
    engine
        .market_cancel_or_reclaim(seller, listing, 20_000)
        .unwrap();
    assert_eq!(engine.inventories[&seller].count_available("wood"), 10);
    assert!(
        engine
            .market_cancel_or_reclaim(seller, listing, 20_001)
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
    let trade = engine.trade_request(a, b, 2_000).unwrap();
    engine.trade_accept(trade, b, 2_001).unwrap();
    engine.trade_set_tokens(trade, b, 100, 2_002).unwrap();
    engine.trade_add_instance(trade, a, sword, 2_003).unwrap();
    // The slot the sword left is taken before the trade is cancelled.
    fill_slots(&mut engine, a, 100);
    engine
        .trade_cancel_or_disconnect(trade, false, 2_004)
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
        .add_stack(&cat, "wood", 5)
        .unwrap();
    let trade = engine.trade_request(a, b, 2_000).unwrap();
    // Still Requested: nothing may be reserved yet.
    assert!(engine.trade_add_stack(trade, a, "wood", 5, 2_001).is_err());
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
        .market_cancel_or_reclaim(seller, listing, 2_020)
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

    let trade = engine.trade_request(alice, bob, 2_000).unwrap();
    engine.trade_accept(trade, bob, 2_001).unwrap();
    assert!(matches!(
        engine.trade_add_instance(trade, alice, saddle, 2_002),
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
        .market_cancel_or_reclaim(alice, listing, 2_006)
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
        engine.trade_add_instance(trade, alice, weapon, 2_007),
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
