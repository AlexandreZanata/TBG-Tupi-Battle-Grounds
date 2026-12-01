//! Account, session, Argon2id parameter, and prepare/commit transfer types (`BE014`, `C010`).

use std::collections::BTreeSet;
use std::fmt;

use argon2::{Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version};
use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, SessionGeneration, SessionId, TimestampMs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountRole {
    Player,
    Moderator,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountStatus {
    Active,
    Suspended,
}

/// Public account record (`tbg_origins.accounts`). Never exposes plaintext passwords.
#[derive(Clone)]
pub struct Account {
    pub account_id: AccountId,
    pub username: String,
    pub email: Option<String>,
    pub password_hash: String,
    pub role: AccountRole,
    pub status: AccountStatus,
    pub suspension_reason: Option<String>,
    pub session_generation: SessionGeneration,
    pub character_ids: BTreeSet<CharacterId>,
    pub active_character_id: Option<CharacterId>,
    pub created_at_ms: TimestampMs,
}

/// Debug output never carries the password hash, email or moderator note (BE024).
impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("account_id", &self.account_id)
            .field("role", &self.role)
            .field("status", &self.status)
            .field("session_generation", &self.session_generation)
            .field("characters", &self.character_ids.len())
            .finish_non_exhaustive()
    }
}

/// Active authenticated session (`tbg_origins.account_sessions`). Stores token hashes only.
#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub session_id: SessionId,
    pub account_id: AccountId,
    pub token_hash: [u8; 32],
    pub refresh_token_hash: [u8; 32],
    pub session_generation: SessionGeneration,
    pub issued_at_ms: TimestampMs,
    pub expires_at_ms: TimestampMs,
    pub revoked_at_ms: Option<TimestampMs>,
    /// When the first login of this refresh chain happened; rotation keeps it,
    /// so a refresh token never extends a chain past `refresh_ttl_ms`.
    pub chain_started_at_ms: TimestampMs,
}

/// Returned once to the caller upon login or refresh; never persisted in plaintext.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedSession {
    pub session_id: SessionId,
    pub account_id: AccountId,
    pub role: AccountRole,
    pub session_generation: SessionGeneration,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_ms: TimestampMs,
}

impl fmt::Debug for IssuedSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IssuedSession")
            .field("account_id", &self.account_id)
            .field("role", &self.role)
            .field("session_generation", &self.session_generation)
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("expires_at_ms", &self.expires_at_ms)
            .finish_non_exhaustive()
    }
}

/// Verified caller identity attached to every authenticated domain command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthenticatedSession {
    pub account_id: AccountId,
    pub role: AccountRole,
    pub session_generation: SessionGeneration,
    pub active_character_id: Option<CharacterId>,
}

#[derive(Debug, Clone)]
pub(super) struct RecoveryToken {
    pub(super) account_id: AccountId,
    pub(super) token_hash: [u8; 32],
    pub(super) expires_at_ms: TimestampMs,
    pub(super) used: bool,
}

/// Argon2id cost parameters passed to the off-lock blocking pool (`BE014`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Argon2Params {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Argon2Params {
    fn build(self) -> BackendResult<Argon2<'static>> {
        let params = Params::new(self.m_cost_kib, self.t_cost, self.p_cost, None)
            .map_err(|e| BackendError::InvalidState(format!("invalid argon2 params: {e}")))?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }

    /// Computes a salted Argon2id v19 PHC string (CPU/RAM heavy; run outside the engine lock).
    pub fn hash_password(self, password: &str) -> BackendResult<String> {
        Ok(self
            .build()?
            .hash_password(password.as_bytes())
            .map_err(|e| BackendError::InvalidState(format!("argon2 hash failure: {e}")))?
            .to_string())
    }

    /// Verifies `password` against a stored PHC string (CPU/RAM heavy; run outside the engine lock).
    pub fn verify_password(self, password: &str, stored_hash: &str) -> BackendResult<bool> {
        let parsed = PasswordHash::new(stored_hash)
            .map_err(|e| BackendError::InvalidState(format!("stored hash corrupt: {e}")))?;
        Ok(self
            .build()?
            .verify_password(password.as_bytes(), &parsed)
            .is_ok())
    }

    pub(crate) const fn key(self) -> (u32, u32, u32) {
        (self.m_cost_kib, self.t_cost, self.p_cost)
    }
}

/// Output of `AccountService::prepare_register`; carries no plaintext password (`BE014`).
#[derive(Clone)]
pub struct PreparedRegistration {
    pub(super) username: String,
    pub(super) canonical_username: String,
    pub(super) email: Option<String>,
    pub(super) role: AccountRole,
    pub(super) argon2: Argon2Params,
}

impl PreparedRegistration {
    pub const fn argon2_params(&self) -> Argon2Params {
        self.argon2
    }
}

impl fmt::Debug for PreparedRegistration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedRegistration")
            .field("username", &self.username)
            .field("role", &self.role)
            .field("argon2", &self.argon2)
            .finish_non_exhaustive()
    }
}

/// Output of `AccountService::prepare_login`; redacts the stored hash in `Debug` (`BE014`).
#[derive(Clone)]
pub struct PreparedLogin {
    pub(super) account_id: Option<AccountId>,
    pub(super) stored_hash: Option<String>,
    pub(super) argon2: Argon2Params,
}

impl PreparedLogin {
    pub const fn argon2_params(&self) -> Argon2Params {
        self.argon2
    }

    pub fn stored_hash(&self) -> Option<&str> {
        self.stored_hash.as_deref()
    }
}

impl fmt::Debug for PreparedLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedLogin")
            .field("known_account", &self.account_id.is_some())
            .field("argon2", &self.argon2)
            .finish_non_exhaustive()
    }
}

/// Output of `AccountService::prepare_password_recovery`; redacts token hash in `Debug`.
#[derive(Clone)]
pub struct PreparedPasswordRecovery {
    pub(super) account_id: AccountId,
    pub(super) token_hash: [u8; 32],
    pub(super) argon2: Argon2Params,
}

impl PreparedPasswordRecovery {
    pub const fn argon2_params(&self) -> Argon2Params {
        self.argon2
    }
}

impl fmt::Debug for PreparedPasswordRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedPasswordRecovery")
            .field("account_id", &self.account_id)
            .field("argon2", &self.argon2)
            .finish_non_exhaustive()
    }
}

/// Argon2id parameters (OWASP production default vs fast deterministic test profile).
#[derive(Debug, Clone, Copy)]
pub struct AuthConfig {
    pub argon2_m_cost_kib: u32,
    pub argon2_t_cost: u32,
    pub argon2_p_cost: u32,
    pub session_ttl_ms: u64,
    /// A refresh chain ends this long after its login, however often it rotates.
    pub refresh_ttl_ms: u64,
    pub recovery_ttl_ms: u64,
    pub max_characters_per_account: usize,
    /// Per client key (IP or connection) and window.
    pub max_login_attempts_per_window: u32,
    /// Failed logins per account and window, whatever the client (credential stuffing).
    pub max_failed_logins_per_account: u32,
    /// Registrations and recovery requests per client key or account and window.
    pub max_registrations_per_window: u32,
    pub max_recoveries_per_window: u32,
    /// Session records kept per account, revoked ones included.
    pub max_sessions_per_account: usize,
    pub login_window_ms: u64,
}

impl AuthConfig {
    /// Production Argon2id profile balanced for 4-vCPU single VPS.
    pub const fn production() -> Self {
        Self {
            argon2_m_cost_kib: 19_456,
            argon2_t_cost: 2,
            argon2_p_cost: 1,
            session_ttl_ms: 8 * 60 * 60 * 1_000,
            refresh_ttl_ms: 30 * 24 * 60 * 60 * 1_000,
            recovery_ttl_ms: 15 * 60 * 1_000,
            max_characters_per_account: 4,
            max_login_attempts_per_window: 10,
            max_failed_logins_per_account: 10,
            max_registrations_per_window: 5,
            max_recoveries_per_window: 3,
            max_sessions_per_account: 5,
            login_window_ms: 60_000,
        }
    }

    /// Lightweight Argon2id profile for fast automated test suites (still real Argon2id!).
    pub const fn fast_test() -> Self {
        Self {
            argon2_m_cost_kib: 1_024,
            argon2_t_cost: 1,
            argon2_p_cost: 1,
            session_ttl_ms: 8 * 60 * 60 * 1_000,
            refresh_ttl_ms: 30 * 24 * 60 * 60 * 1_000,
            recovery_ttl_ms: 15 * 60 * 1_000,
            max_characters_per_account: 4,
            max_login_attempts_per_window: 10,
            max_failed_logins_per_account: 10,
            max_registrations_per_window: 5,
            max_recoveries_per_window: 3,
            max_sessions_per_account: 5,
            login_window_ms: 60_000,
        }
    }

    pub const fn argon2_params(&self) -> Argon2Params {
        Argon2Params {
            m_cost_kib: self.argon2_m_cost_kib,
            t_cost: self.argon2_t_cost,
            p_cost: self.argon2_p_cost,
        }
    }
}
