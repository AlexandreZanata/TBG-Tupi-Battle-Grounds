//! Account input validation, Argon2id PHC verification, and bounded rate-limit maps (`BE014`).

use std::collections::BTreeMap;

use argon2::PasswordHash;

use crate::error::{BackendError, BackendResult};
use crate::ids::TimestampMs;

/// Rate-limit and retired-token maps hold at most this many keys; past it,
/// new keys are refused until stale ones are pruned (no unbounded growth).
pub(super) const MAX_TRACKED_KEYS: usize = 65_536;
/// Stale records are swept at most this often.
pub(super) const PRUNE_INTERVAL_MS: u64 = 60_000;

/// A fixed-window counter per key.
pub(super) type RateMap<K> = BTreeMap<K, (TimestampMs, u32)>;

/// Count one attempt in a fixed window; refuse past `limit`, and refuse new
/// keys once `MAX_TRACKED_KEYS` are tracked (stale ones are pruned first).
pub(super) fn hit<K: Ord>(
    map: &mut RateMap<K>,
    key: K,
    limit: u32,
    window_ms: u64,
    now_ms: TimestampMs,
) -> BackendResult<()> {
    if !map.contains_key(&key) && map.len() >= MAX_TRACKED_KEYS {
        return Err(BackendError::RateLimited("rate tracking saturated".into()));
    }
    let entry = map.entry(key).or_insert((now_ms, 0));
    if now_ms.saturating_sub(entry.0) >= window_ms {
        *entry = (now_ms, 0);
    }
    if entry.1 >= limit {
        return Err(BackendError::RateLimited("too many attempts".into()));
    }
    entry.1 += 1;
    Ok(())
}

pub(super) fn validate_username(username: &str) -> BackendResult<()> {
    let valid_len = (3..=32).contains(&username.len());
    let valid_chars = username
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if !valid_len || !valid_chars {
        return Err(BackendError::InvalidInput(
            "username must be 3..=32 ASCII letters, digits, '_', '.', or '-'".into(),
        ));
    }
    Ok(())
}

/// Lower-cased, at most 254 bytes, one `@` with text on both sides, printable ASCII.
pub(super) fn validate_email(email: &str) -> BackendResult<String> {
    let valid = (3..=254).contains(&email.len())
        && email.bytes().all(|b| b.is_ascii_graphic())
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.contains('@')
        });
    if !valid {
        return Err(BackendError::InvalidInput(
            "email is not a valid address".into(),
        ));
    }
    Ok(email.to_ascii_lowercase())
}

pub(super) fn validate_password(password: &str) -> BackendResult<()> {
    if !(8..=128).contains(&password.len()) {
        return Err(BackendError::InvalidInput(
            "password must be 8..=128 characters".into(),
        ));
    }
    Ok(())
}

pub(super) fn validate_argon2id_phc(phc: &str) -> BackendResult<()> {
    if !phc.starts_with("$argon2id$") {
        return Err(BackendError::InvalidState(
            "password hash must be an argon2id PHC string".into(),
        ));
    }
    PasswordHash::new(phc)
        .map_err(|e| BackendError::InvalidState(format!("invalid argon2id PHC hash: {e}")))?;
    Ok(())
}
