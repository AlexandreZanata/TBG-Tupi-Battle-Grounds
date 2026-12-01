//! Commerce caps, maintenance sweep, wire secret redaction, and unique audit IDs (`BE008`, `BE009`, `BE014`).

//! lifetimes, the maintenance sweep) and secrets never print.

use tbg_world_backend::accounts::AccountRole;
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::maintenance::{MAX_LISTING_TTL_MS, MAX_OPEN_TRADES_PER_CHARACTER};
use tbg_world_backend::protocol::{DomainCommand, Secret};
use tbg_world_backend::trade::TradeState;

use crate::support::{engine, player};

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
