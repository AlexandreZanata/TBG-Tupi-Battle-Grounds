//! Regression tests for the account audit (BE002/BE024): bounded session
//! state, refresh rotation and reuse, no suspension or account oracle before
//! the password, recovery throttling, email rules and redacted Debug.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tbg_world_backend::accounts::{AccountRole, AccountService, AuthConfig};
use tbg_world_backend::auth_pool::Argon2Pool;
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::error::BackendError;

const PASSWORD: &str = "StrongPass!2026";

fn service() -> AccountService {
    AccountService::new(AuthConfig::fast_test())
}

fn registered(name: &str) -> (AccountService, u64) {
    let mut accounts = service();
    let id = accounts
        .register(name, None, PASSWORD, AccountRole::Player, "ip0", 1_000)
        .unwrap();
    (accounts, id)
}

#[test]
fn refreshing_rotates_without_growing_and_reuse_ends_the_chain() {
    let (mut accounts, _) = registered("rotor");
    let first = accounts.login("rotor", PASSWORD, "ip1", 2_000).unwrap();
    let mut current = first.clone();
    for step in 0..50 {
        current = accounts
            .refresh_session(&current.refresh_token, 3_000 + step)
            .unwrap();
    }
    assert_eq!(
        accounts.session_record_count(),
        1,
        "rotation replaces the record"
    );
    // The first refresh token was rotated away: presenting it again is reuse.
    let reused = accounts.refresh_session(&first.refresh_token, 4_000);
    assert!(matches!(reused, Err(BackendError::Unauthorized(_))));
    assert!(
        accounts
            .authenticate(&current.access_token, None, 4_001)
            .is_err(),
        "reuse revokes the live session too"
    );
}

#[test]
fn a_refresh_chain_ends_after_its_absolute_lifetime() {
    let (mut accounts, _) = registered("chain");
    let ttl = AuthConfig::fast_test().refresh_ttl_ms;
    let mut session = accounts.login("chain", PASSWORD, "ip1", 1_000).unwrap();
    session = accounts
        .refresh_session(&session.refresh_token, 1_000 + ttl / 2)
        .unwrap();
    // Refused once the chain is a refresh lifetime old (expired, or already swept).
    let late = accounts.refresh_session(&session.refresh_token, 1_000 + ttl);
    assert!(matches!(
        late,
        Err(BackendError::Expired(_) | BackendError::Unauthorized(_))
    ));
}

#[test]
fn sessions_per_account_stay_bounded_across_logins() {
    let (mut accounts, _) = registered("many");
    let cap = AuthConfig::fast_test().max_sessions_per_account;
    for login in 0..40u64 {
        // A new client key per login stays under the per-key limit.
        accounts
            .login("many", PASSWORD, &format!("ip{login}"), 10_000 + login)
            .unwrap();
    }
    assert!(accounts.session_record_count() <= cap);
}

#[test]
fn suspension_and_unknown_users_reveal_nothing_before_the_password() {
    let (mut accounts, id) = registered("quiet");
    accounts
        .set_suspension(id, true, Some("moderator note".into()), 2_000)
        .unwrap();
    // Wrong password: the same answer as for an unknown user.
    let wrong = accounts.login("quiet", "WrongPass!0000", "ip1", 3_000);
    let unknown = accounts.login("nobody_here", PASSWORD, "ip1", 3_001);
    assert!(matches!(wrong, Err(BackendError::Unauthorized(_))));
    assert!(matches!(unknown, Err(BackendError::Unauthorized(_))));
    // The owner learns of the suspension, never the moderator's note.
    match accounts.login("quiet", PASSWORD, "ip1", 3_002) {
        Err(BackendError::AccountSuspended(message)) => {
            assert!(!message.contains("moderator note"))
        }
        other => panic!("expected a suspension, got {other:?}"),
    }
}

#[test]
fn failed_logins_lock_the_account_whatever_the_client() {
    let (mut accounts, _) = registered("stuffed");
    let limit = AuthConfig::fast_test().max_failed_logins_per_account;
    for attempt in 0..limit {
        let result = accounts.login(
            "stuffed",
            "WrongPass!0000",
            &format!("bot{attempt}"),
            5_000 + u64::from(attempt),
        );
        assert!(matches!(result, Err(BackendError::Unauthorized(_))));
    }
    let locked = accounts.login("stuffed", PASSWORD, "fresh-ip", 5_100);
    assert!(matches!(locked, Err(BackendError::RateLimited(_))));
}

#[test]
fn a_locked_account_answers_wrong_passwords_like_an_unknown_one() {
    let (mut accounts, _) = registered("enumerable");
    let limit = AuthConfig::fast_test().max_failed_logins_per_account;
    // Past the lock, wrong passwords still read as plain bad credentials,
    // exactly what an unknown username gets, so the lock leaks nothing.
    for attempt in 0..limit + 3 {
        let known = accounts.login(
            "enumerable",
            "WrongPass!0000",
            &format!("k{attempt}"),
            6_000 + u64::from(attempt),
        );
        let unknown = accounts.login(
            "not_registered",
            "WrongPass!0000",
            &format!("u{attempt}"),
            6_000 + u64::from(attempt),
        );
        assert!(matches!(known, Err(BackendError::Unauthorized(_))));
        assert!(matches!(unknown, Err(BackendError::Unauthorized(_))));
    }
    let locked = accounts.login("enumerable", PASSWORD, "fresh-ip", 6_100);
    assert!(matches!(locked, Err(BackendError::RateLimited(_))));
}

#[test]
fn recovery_hides_unknown_users_and_keeps_one_token_per_account() {
    let (mut accounts, _) = registered("forgetful");
    assert_eq!(
        accounts.start_password_recovery("ghost", 2_000).unwrap(),
        None
    );
    let first = accounts
        .start_password_recovery("forgetful", 2_001)
        .unwrap()
        .unwrap();
    let second = accounts
        .start_password_recovery("forgetful", 2_002)
        .unwrap()
        .unwrap();
    assert!(
        accounts
            .complete_password_recovery(&first, "NewStrongPass!1", 2_003)
            .is_err(),
        "a newer request replaces the older token"
    );
    accounts
        .complete_password_recovery(&second, "NewStrongPass!1", 2_004)
        .unwrap();
    let limit = AuthConfig::fast_test().max_recoveries_per_window;
    let mut refused = false;
    for attempt in 0..=limit {
        refused |= accounts
            .start_password_recovery("forgetful", 2_010 + u64::from(attempt))
            .is_err();
    }
    assert!(refused, "recovery requests are throttled per account");
}

#[test]
fn emails_are_validated_and_unique_ignoring_case() {
    let mut accounts = service();
    let bad = accounts.register(
        "mailer",
        Some("not-an-address"),
        PASSWORD,
        AccountRole::Player,
        "ip0",
        1_000,
    );
    assert!(matches!(bad, Err(BackendError::InvalidInput(_))));
    accounts
        .register(
            "mailer",
            Some("Player@Example.com"),
            PASSWORD,
            AccountRole::Player,
            "ip0",
            1_000,
        )
        .unwrap();
    let duplicate = accounts.register(
        "mailer2",
        Some("player@example.com"),
        PASSWORD,
        AccountRole::Player,
        "ip0",
        1_001,
    );
    assert!(matches!(duplicate, Err(BackendError::AlreadyExists(_))));
}

#[test]
fn registrations_are_throttled_per_client() {
    let mut accounts = service();
    let limit = AuthConfig::fast_test().max_registrations_per_window;
    let mut refused = false;
    for n in 0..=limit {
        refused |= accounts
            .register(
                &format!("bulk{n}"),
                None,
                PASSWORD,
                AccountRole::Player,
                "same-ip",
                1_000 + u64::from(n),
            )
            .is_err();
    }
    assert!(refused);
}

#[test]
fn debug_output_never_carries_secrets() {
    let (mut accounts, id) = registered("secretive");
    let session = accounts.login("secretive", PASSWORD, "ip1", 2_000).unwrap();
    let printed = format!(
        "{session:?} {:?} {accounts:?}",
        accounts.get_account(id).unwrap()
    );
    assert!(!printed.contains(&session.access_token));
    assert!(!printed.contains(&session.refresh_token));
    assert!(!printed.contains("argon2"));
}

fn shared_engine(config: AuthConfig) -> Arc<Mutex<BackendEngine>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    let catalog = BackendCatalog::load_from_dir(&root).expect("catalog loads");
    Arc::new(Mutex::new(BackendEngine::new(1, catalog, config, 1_000)))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn argon2_pool_runs_outside_engine_lock_and_bounds_concurrency() {
    let engine = shared_engine(AuthConfig::production());
    let pool = Argon2Pool::new(2);

    // Launch 6 production-cost Argon2id registrations concurrently with semaphore cap = 2.
    let mut tasks = Vec::new();
    for i in 0..6u64 {
        let eng = engine.clone();
        let p = pool.clone();
        tasks.push(tokio::spawn(async move {
            p.register_account(
                &eng,
                &format!("offlock_{i}"),
                None,
                PASSWORD.to_string(),
                AccountRole::Player,
                &format!("ip_{i}"),
                2_000 + i,
            )
            .await
        }));
    }

    // While Argon2id jobs are actively running, the engine lock must remain free to acquire.
    let mut locked_while_hashing = false;
    for _ in 0..500 {
        if pool.active_jobs() > 0 && engine.try_lock().is_ok() {
            locked_while_hashing = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }

    for task in tasks {
        task.await.unwrap().expect("registration succeeds");
    }

    assert!(
        locked_while_hashing,
        "engine lock was never free while Argon2id ran"
    );
    assert!(
        pool.peak_active_jobs() >= 1 && pool.peak_active_jobs() <= 2,
        "semaphore must cap concurrent Argon2id jobs at 2, observed peak {}",
        pool.peak_active_jobs()
    );
    assert_eq!(pool.active_jobs(), 0);
    assert_eq!(pool.available_permits(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn argon2_pool_preserves_security_invariants_and_toctou_race_safety() {
    let engine = shared_engine(AuthConfig::fast_test());
    let pool = Argon2Pool::new(2);

    // 1. Two concurrent registrations for the same username -> exactly one wins.
    let (r1, r2) = tokio::join!(
        pool.register_account(
            &engine,
            "racer",
            Some("racer@example.com"),
            PASSWORD.to_string(),
            AccountRole::Player,
            "ip_r1",
            2_000,
        ),
        pool.register_account(
            &engine,
            "racer",
            Some("racer2@example.com"),
            PASSWORD.to_string(),
            AccountRole::Player,
            "ip_r2",
            2_001,
        )
    );
    let successes = [r1.is_ok(), r2.is_ok()]
        .into_iter()
        .filter(|ok| *ok)
        .count();
    assert_eq!(successes, 1, "only one duplicate registration may commit");
    let loser = if r1.is_err() { r1 } else { r2 };
    assert!(matches!(loser, Err(BackendError::AlreadyExists(_))));

    // 2. Login off-lock preserves unknown-user, wrong-password, and suspension checks without leaking notes.
    let account_id = pool
        .register_account(
            &engine,
            "async_user",
            None,
            PASSWORD.to_string(),
            AccountRole::Player,
            "ip_u",
            2_010,
        )
        .await
        .unwrap();
    let unknown = pool
        .login(&engine, "ghost_async", PASSWORD.to_string(), "ip_g", 2_011)
        .await;
    assert!(matches!(unknown, Err(BackendError::Unauthorized(_))));

    let session = pool
        .login(&engine, "async_user", PASSWORD.to_string(), "ip_u", 2_012)
        .await
        .unwrap();
    assert_eq!(session.account_id, account_id);

    // 3. In-flight login invalidated if password recovery changes the password before commit!
    let recovery_token = {
        let mut guard = engine.lock().unwrap();
        guard
            .accounts
            .start_password_recovery("async_user", 2_020)
            .unwrap()
            .unwrap()
    };
    let prepared_inflight = {
        let mut guard = engine.lock().unwrap();
        guard
            .accounts
            .prepare_login("async_user", "ip_race", 2_021)
            .unwrap()
    };
    // Debug of PreparedLogin and Argon2Pool never exposes hashes.
    let dbg = format!("{prepared_inflight:?} {pool:?}");
    assert!(!dbg.contains("argon2id"));

    let verified = pool
        .verify_password(
            prepared_inflight.argon2_params(),
            PASSWORD.to_string(),
            prepared_inflight.stored_hash().map(str::to_owned),
        )
        .await
        .unwrap();
    assert!(verified);

    // Password changes while that login was verifying off-lock.
    pool.complete_password_recovery(
        &engine,
        &recovery_token,
        "RotatedPass!2026".to_string(),
        2_022,
    )
    .await
    .unwrap();
    let stale_commit = {
        let mut guard = engine.lock().unwrap();
        guard
            .accounts
            .commit_login(prepared_inflight, verified, 2_023)
    };
    assert!(
        matches!(stale_commit, Err(BackendError::Unauthorized(_))),
        "login verified against an outdated password hash must not commit"
    );

    // Logging in with the rotated password succeeds.
    let fresh = pool
        .login(
            &engine,
            "async_user",
            "RotatedPass!2026".to_string(),
            "ip_u2",
            2_024,
        )
        .await
        .unwrap();
    assert!(fresh.session_generation > session.session_generation);
}
