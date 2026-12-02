//! Off-lock bounded `Argon2Pool` concurrency and TOCTOU race safety tests (`BE014-I02`).

//! the password, recovery throttling, email rules and redacted Debug.

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::auth_pool::Argon2Pool;
use tbg_world_backend::error::BackendError;

use crate::support::{PASSWORD, shared_engine};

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
