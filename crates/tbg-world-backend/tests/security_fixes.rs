//! Regression tests for the security audit: authority stays on the server
//! (PvP, guild chat, speakers), state stays bounded (open trades, listing
//! lifetimes, the maintenance sweep) and secrets never print.

use std::path::PathBuf;

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{SeededRng, Uuid128};
use tbg_world_backend::loot::{KillPosition, KillRewardKey, MAX_KILL_REWARD_DISTANCE_CM};
use tbg_world_backend::maintenance::{MAX_LISTING_TTL_MS, MAX_OPEN_TRADES_PER_CHARACTER};
use tbg_world_backend::protocol::{DomainCommand, Secret};
use tbg_world_backend::social::ChatChannel;
use tbg_world_backend::trade::TradeState;

fn engine() -> BackendEngine {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    let catalog = BackendCatalog::load_from_dir(&root).expect("backend catalog loads");
    BackendEngine::new(1, catalog, AuthConfig::fast_test(), 1_000)
}

fn player(engine: &mut BackendEngine, name: &str, tokens: i64) -> (u64, u64) {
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
            .credit_from_mint(
                character,
                tokens,
                Uuid128::random_v4().unwrap(),
                "seed",
                1_000,
            )
            .unwrap();
    }
    (account, character)
}

#[test]
fn the_server_decides_pvp_from_the_target() {
    let mut engine = engine();
    let (_, a) = player(&mut engine, "duelist_a", 0);
    let (_, b) = player(&mut engine, "duelist_b", 0);
    // Aiming at another player outside a PvP territory is refused whatever
    // the client claims; aiming at nobody is PvE.
    let pvp = engine.activate_ability(a, "field_herb_mend", Some(b), Uuid128::from_u128(1), 2_000);
    assert!(matches!(pvp, Err(BackendError::PermissionDenied(_))));
    let ghost = engine.activate_ability(
        a,
        "field_herb_mend",
        Some(9_999),
        Uuid128::from_u128(2),
        2_001,
    );
    assert!(matches!(ghost, Err(BackendError::NotFound(_))));
}

#[test]
fn guild_chat_needs_membership_and_an_owned_speaker() {
    let mut engine = engine();
    let (account_a, a) = player(&mut engine, "guilder_a", 0);
    let (account_b, b) = player(&mut engine, "guilder_b", 0);
    let guild = engine.social.create_guild(a, "Tupi Riders", 2_000).unwrap();
    engine
        .send_chat(
            account_a,
            a,
            ChatChannel::Guild(guild),
            "hello guild",
            2_001,
        )
        .unwrap();
    let outsider = engine.send_chat(account_b, b, ChatChannel::Guild(guild), "let me in", 2_002);
    assert!(matches!(outsider, Err(BackendError::PermissionDenied(_))));
    let impostor = engine.send_chat(account_b, a, ChatChannel::Global, "I am A", 2_003);
    assert!(matches!(impostor, Err(BackendError::PermissionDenied(_))));
}

#[test]
fn open_trades_and_listing_lifetimes_are_capped() {
    let mut engine = engine();
    let (_, a) = player(&mut engine, "busy_trader", 0);
    let mut partners = Vec::new();
    for n in 0..=MAX_OPEN_TRADES_PER_CHARACTER {
        partners.push(player(&mut engine, &format!("partner{n}"), 0).1);
    }
    for (n, partner) in partners.iter().enumerate() {
        let result = engine.trade_request(
            a,
            *partner,
            Uuid128::from_u128(10 + n as u128),
            2_000 + n as u64,
        );
        if n < MAX_OPEN_TRADES_PER_CHARACTER {
            result.unwrap();
        } else {
            assert!(matches!(result, Err(BackendError::RateLimited(_))));
        }
    }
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
            Uuid128::from_u128(6),
            "test_seed",
            1_000,
        )
        .unwrap();
    let forever = engine.market_list_stack(
        a,
        "wood",
        5,
        10,
        MAX_LISTING_TTL_MS + 1,
        Uuid128::from_u128(7),
        3_000,
    );
    assert!(matches!(forever, Err(BackendError::InvalidInput(_))));
}

#[test]
fn the_sweep_expires_open_escrow_and_drops_old_settled_records() {
    let mut engine = engine();
    let (_, a) = player(&mut engine, "sweep_a", 0);
    let (_, b) = player(&mut engine, "sweep_b", 100);
    let trade = engine
        .trade_request(a, b, Uuid128::from_u128(20), 2_000)
        .unwrap();
    engine
        .trade_accept(trade, b, Uuid128::from_u128(21), 2_001)
        .unwrap();
    engine
        .trade_set_tokens(trade, b, 100, Uuid128::from_u128(22), 2_002)
        .unwrap();
    assert_eq!(engine.ledger.balance(b).reserved, 100);
    // An hour on, the trade has expired: the sweep returns its escrow.
    let later = 2_000 + 60 * 60 * 1_000;
    engine.run_maintenance(later);
    assert_eq!(engine.ledger.balance(b).reserved, 0);
    assert_eq!(engine.ledger.balance(b).available, 100);
    assert_eq!(engine.trades[&trade].state, TradeState::Expired);
    engine.run_maintenance(later + 2 * 24 * 60 * 60 * 1_000);
    assert!(
        !engine.trades.contains_key(&trade),
        "a settled trade is dropped after retention"
    );
    engine.reconcile_economy().unwrap();
}

#[test]
fn passwords_and_tokens_never_print() {
    let login = DomainCommand::Login {
        username: "someone".into(),
        password: Secret("hunter2hunter2".into()),
    };
    let printed = format!("{login:?}");
    assert!(!printed.contains("hunter2"));
    assert!(printed.contains("someone"));
}

#[test]
fn audit_ids_stay_unique_after_the_in_memory_log_is_trimmed() {
    let mut engine = engine();
    let (_, target) = player(&mut engine, "audited", 0);
    let grant = |engine: &mut BackendEngine, n: u128, now: u64| {
        engine
            .admin_grant_tokens(
                "admin-bia",
                AccountRole::Admin,
                target,
                1,
                "audit id regression",
                Uuid128::from_u128(50_000 + n),
                now,
            )
            .unwrap();
    };
    let max_log = tbg_world_backend::maintenance::MAX_IN_MEMORY_LOG as u128;
    for n in 0..=max_log {
        grant(&mut engine, n, 2_000);
    }
    engine.run_maintenance(2_000);
    grant(&mut engine, max_log + 1, 2_001);
    let ids: Vec<u64> = engine
        .admin_audit_logs()
        .iter()
        .map(|entry| entry.audit_id)
        .collect();
    let mut unique = ids.clone();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "audit ids repeat");
    assert_eq!(ids.last().copied(), Some(max_log as u64 + 2));
}

#[test]
fn crafting_station_is_derived_from_region_and_proximity() {
    let mut engine = engine();
    let (_, crafter) = player(&mut engine, "smith_a", 100);
    let cat = engine.catalog().clone();
    {
        let inv = engine.inventories.get_mut(&crafter).unwrap();
        for (idx, (item_id, qty)) in [
            ("wood", 4),
            ("animal_bone", 3),
            ("toxodon_hide", 2),
            ("healing_herb", 2),
            ("plant_fiber", 2),
        ]
        .into_iter()
        .enumerate()
        {
            inv.deliver_reward_item(
                &cat,
                &mut engine.items,
                item_id,
                qty,
                Uuid128::from_u128(59_000 + idx as u128),
                "test_seed",
                1_000,
            )
            .unwrap();
        }
    }

    // Move just outside capital_workbench radius (1200 + 601 > 600 cm).
    engine.characters.get_mut(&crafter).unwrap().x_cm = 1_801;
    assert!(engine.nearby_crafting_stations(crafter).unwrap().is_empty());
    let out_of_radius = engine.craft_recipe(
        crafter,
        "frontier_weapon_recipe",
        None,
        Uuid128::from_u128(60_001),
        2_000,
    );
    assert!(matches!(out_of_radius, Err(BackendError::OutOfRange(_))));
    assert_eq!(engine.inventories[&crafter].count_available("wood"), 4);
    assert_eq!(engine.ledger.balance(crafter).available, 100);

    // Same coordinates as capital_workbench, but in outer_forest -> refused.
    {
        let p = engine.characters.get_mut(&crafter).unwrap();
        p.region_id = "outer_forest".into();
        p.x_cm = 1_200;
        p.z_cm = 800;
    }
    let wrong_region = engine.craft_recipe(
        crafter,
        "frontier_weapon_recipe",
        None,
        Uuid128::from_u128(60_002),
        2_001,
    );
    assert!(matches!(wrong_region, Err(BackendError::OutOfRange(_))));

    // Station-less recipes still work in outer_forest.
    engine
        .craft_recipe(
            crafter,
            "healing_herb_bundle",
            None,
            Uuid128::from_u128(60_003),
            2_002,
        )
        .expect("station-less recipe works away from any station");

    // Return to capital within capital_workbench radius -> succeeds (BE011-I01).
    engine.characters.get_mut(&crafter).unwrap().region_id = "capital".into();
    assert_eq!(
        engine.nearby_crafting_stations(crafter).unwrap(),
        vec!["capital_workbench"]
    );
    engine
        .craft_recipe(
            crafter,
            "frontier_weapon_recipe",
            None,
            Uuid128::from_u128(60_004),
            2_003,
        )
        .expect("workbench recipe succeeds within derived station radius");
}

#[test]
fn kill_reward_requires_same_region_and_max_distance() {
    let mut engine = engine();
    let (_, hunter) = player(&mut engine, "hunter_range", 0);
    let mut rng = SeededRng::new(101);
    let key = |ordinal: u64| KillRewardKey {
        world_id: 1,
        region_run_id: Uuid128::from_u128(88),
        spawn_ordinal: ordinal,
    };

    // Hunter is in capital while capybara lives in outer_forest -> refused.
    let wrong_region = engine.settle_creature_kill_reward(
        hunter,
        "capybara",
        &KillPosition::new("outer_forest", 1_200, 800),
        key(1),
        &mut rng,
        Uuid128::from_u128(70_001),
        2_000,
    );
    assert!(matches!(wrong_region, Err(BackendError::OutOfRange(_))));
    assert_eq!(engine.ledger.balance(hunter).available, 0);

    // Move hunter to outer_forest, but claim a capybara defeated in capital -> refused.
    engine.characters.get_mut(&hunter).unwrap().region_id = "outer_forest".into();
    let bogus_creature_region = engine.settle_creature_kill_reward(
        hunter,
        "capybara",
        &KillPosition::new("capital", 1_200, 800),
        key(2),
        &mut rng,
        Uuid128::from_u128(70_002),
        2_001,
    );
    assert!(matches!(
        bogus_creature_region,
        Err(BackendError::OutOfRange(_))
    ));

    // Same region, but 1 cm beyond MAX_KILL_REWARD_DISTANCE_CM -> refused.
    let too_far = engine.settle_creature_kill_reward(
        hunter,
        "capybara",
        &KillPosition::new(
            "outer_forest",
            1_200 + MAX_KILL_REWARD_DISTANCE_CM as i32 + 1,
            800,
        ),
        key(3),
        &mut rng,
        Uuid128::from_u128(70_003),
        2_002,
    );
    assert!(matches!(too_far, Err(BackendError::OutOfRange(_))));
    assert_eq!(engine.ledger.balance(hunter).available, 0);
    assert_eq!(engine.characters[&hunter].xp, 0);

    // Exact boundary distance in the creature's region -> settles cleanly (BE006).
    let exact = engine
        .settle_creature_kill_reward(
            hunter,
            "capybara",
            &KillPosition::new(
                "outer_forest",
                1_200 + MAX_KILL_REWARD_DISTANCE_CM as i32,
                800,
            ),
            key(4),
            &mut rng,
            Uuid128::from_u128(70_004),
            2_003,
        )
        .expect("kill within max range in same region settles");
    assert!(exact.xp_granted > 0);
    assert!(engine.ledger.balance(hunter).available > 0);
}
