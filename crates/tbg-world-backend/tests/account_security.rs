//! Regression tests for the account audit (BE002/BE024): bounded session
//! state, refresh rotation and reuse, no suspension or account oracle before
//! the password, recovery throttling, email rules and redacted Debug.

use tbg_world_backend::accounts::{AccountRole, AccountService, AuthConfig};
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
