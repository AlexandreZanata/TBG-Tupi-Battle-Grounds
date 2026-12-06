//! Reserved balances, pending reward spillover, kill idempotency, and atomic crafting (`BE003`, `BE005`, `BE006`, `BE011`, `BE012`).

use tbg_world_backend::content::EquipSlot;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{SeededRng, Uuid128};
use tbg_world_backend::loot::{KillPosition, KillRewardKey};

use crate::support::{new_test_engine, setup_player};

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
    let price_revision = engine.catalog().shops["frontier_trader"].price_revision;
    let err = engine
        .npc_buy(
            alice,
            "frontier_trader",
            "healing_herb",
            1,
            price_revision,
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
    engine.characters.get_mut(&hunter).unwrap().region_id = "outer-forest".into();
    let kill_pos = KillPosition::new("outer-forest", 1_200, 800);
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

    // Fill remaining pending slots so pending box reaches its cap (20).
    for i in 1..30u128 {
        if engine.inventories[&hunter].pending_rewards.len() >= 20 {
            break;
        }
        let k = KillRewardKey {
            world_id: 1,
            region_run_id: Uuid128::from_u128(500),
            spawn_ordinal: 1 + i as u64,
        };
        match engine.settle_creature_kill_reward(
            hunter,
            "capybara",
            &kill_pos,
            k,
            &mut rng,
            Uuid128::from_u128(200 + i),
            2_000 + i as u64,
        ) {
            Ok(_) => {}
            Err(BackendError::PendingRewardsFull) => {
                assert!(engine.inventories[&hunter].pending_rewards.len() >= 18);
            }
            Err(other) => panic!("unexpected reward failure before pending box cap: {other:?}"),
        }
    }
    assert_eq!(engine.inventories[&hunter].pending_rewards.len(), 20);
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
    engine.characters.get_mut(&hunter).unwrap().region_id = "outer-forest".into();
    let kill_pos = KillPosition::new("outer-forest", 1_200, 800);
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
    let price_revision = engine.catalog().shops["frontier_trader"].price_revision;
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
            price_revision,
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
            price_revision,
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
            price_revision,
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
        .credit_from_mint(crafter, 400, Uuid128::from_u128(402), "seed", 2_005)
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

    // Level up crafter to 2, equip weapon, verify derived stats, wear durability to 0 (stats drop; ADR-0049 made the frontier weapon last 1500), repair, and upgrade!
    engine
        .characters
        .get_mut(&crafter)
        .unwrap()
        .grant_xp(150, &cat);
    engine
        .equip_item(crafter, weapon_id, EquipSlot::Weapon)
        .unwrap();
    let intact = engine.derived_stats(crafter).unwrap();
    engine.equipment[&crafter].apply_wear(&mut engine.items, EquipSlot::Weapon, 1_500);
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
