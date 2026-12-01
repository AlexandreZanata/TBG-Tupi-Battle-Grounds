//! Public accounts, Argon2id authentication, session lifecycle, roles, suspension, and session takeover.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::error::{BackendError, BackendResult};
use crate::ids::{
    AccountId, CharacterId, SessionGeneration, SessionId, TimestampMs, Uuid128, random_token_hex,
    sha256_bytes,
};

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
struct RecoveryToken {
    account_id: AccountId,
    token_hash: [u8; 32],
    expires_at_ms: TimestampMs,
    used: bool,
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
    pub(crate) username: String,
    pub(crate) canonical_username: String,
    pub(crate) email: Option<String>,
    pub(crate) role: AccountRole,
    pub(crate) argon2: Argon2Params,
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
    pub(crate) account_id: Option<AccountId>,
    pub(crate) stored_hash: Option<String>,
    pub(crate) argon2: Argon2Params,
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
    pub(crate) account_id: AccountId,
    pub(crate) token_hash: [u8; 32],
    pub(crate) argon2: Argon2Params,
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

/// Rate-limit and retired-token maps hold at most this many keys; past it,
/// new keys are refused until stale ones are pruned (no unbounded growth).
const MAX_TRACKED_KEYS: usize = 65_536;
/// Stale records are swept at most this often.
const PRUNE_INTERVAL_MS: u64 = 60_000;

/// A fixed-window counter per key.
type RateMap<K> = BTreeMap<K, (TimestampMs, u32)>;

/// Account & session service enforcing Argon2id, rate limits, bounded state and takeover fencing.
///
/// Use the `prepare_*` / `commit_*` split with [`crate::auth_pool::Argon2Pool`] so Argon2id
/// hashing and verification run on a bounded blocking pool outside the engine mutex (`BE014`).
/// The synchronous `register`, `login`, and `complete_password_recovery` convenience wrappers
/// call the same prepare/commit steps inline for single-threaded tests.
#[derive(Clone)]
pub struct AccountService {
    config: AuthConfig,
    next_account_id: AccountId,
    accounts: BTreeMap<AccountId, Account>,
    username_index: BTreeMap<String, AccountId>,
    email_index: BTreeSet<String>,
    sessions_by_token_hash: BTreeMap<[u8; 32], SessionRecord>,
    sessions_by_account: BTreeMap<AccountId, BTreeSet<[u8; 32]>>,
    refresh_index: BTreeMap<[u8; 32], [u8; 32]>,
    /// Rotated refresh hashes: presenting one again revokes the account's sessions.
    retired_refresh: BTreeMap<[u8; 32], (AccountId, TimestampMs)>,
    recovery_tokens: BTreeMap<[u8; 32], RecoveryToken>,
    login_rate: RateMap<String>,
    register_rate: RateMap<String>,
    account_failures: RateMap<AccountId>,
    recovery_rate: RateMap<AccountId>,
    /// Verified against for unknown usernames, so a miss costs the same hash;
    /// made on first use.
    dummy_hash: Option<String>,
    last_prune_ms: TimestampMs,
}

impl fmt::Debug for AccountService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountService")
            .field("accounts", &self.accounts.len())
            .field("sessions", &self.sessions_by_token_hash.len())
            .finish_non_exhaustive()
    }
}

impl AccountService {
    pub fn new(config: AuthConfig) -> Self {
        Self {
            config,
            next_account_id: 1,
            accounts: BTreeMap::new(),
            username_index: BTreeMap::new(),
            email_index: BTreeSet::new(),
            sessions_by_token_hash: BTreeMap::new(),
            sessions_by_account: BTreeMap::new(),
            refresh_index: BTreeMap::new(),
            retired_refresh: BTreeMap::new(),
            recovery_tokens: BTreeMap::new(),
            login_rate: BTreeMap::new(),
            register_rate: BTreeMap::new(),
            account_failures: BTreeMap::new(),
            recovery_rate: BTreeMap::new(),
            dummy_hash: None,
            last_prune_ms: 0,
        }
    }

    pub const fn config(&self) -> &AuthConfig {
        &self.config
    }

    fn dummy_hash(&mut self) -> BackendResult<String> {
        if let Some(hash) = &self.dummy_hash {
            return Ok(hash.clone());
        }
        let hash = self
            .config
            .argon2_params()
            .hash_password(&random_token_hex()?)?;
        self.dummy_hash = Some(hash.clone());
        Ok(hash)
    }

    /// Phase 1 of registration (fast, under lock): validates inputs, uniqueness and rate limit.
    /// Hash the password off-lock with [`Argon2Params::hash_password`], then call [`Self::commit_register`].
    pub fn prepare_register(
        &mut self,
        username: &str,
        email: Option<&str>,
        password: &str,
        role: AccountRole,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<PreparedRegistration> {
        self.prune(now_ms);
        validate_username(username)?;
        validate_password(password)?;
        let email = email.map(validate_email).transpose()?;
        let canonical = username.to_ascii_lowercase();
        if self.username_index.contains_key(&canonical) {
            return Err(BackendError::AlreadyExists(
                "username already registered".into(),
            ));
        }
        if email
            .as_ref()
            .is_some_and(|email| self.email_index.contains(email))
        {
            return Err(BackendError::AlreadyExists(
                "email already registered".into(),
            ));
        }
        let limit = self.config.max_registrations_per_window;
        let window = self.config.login_window_ms;
        hit(
            &mut self.register_rate,
            client_key.to_owned(),
            limit,
            window,
            now_ms,
        )?;
        Ok(PreparedRegistration {
            username: username.to_string(),
            canonical_username: canonical,
            email,
            role,
            argon2: self.config.argon2_params(),
        })
    }

    /// Phase 2 of registration (fast, under lock): re-checks uniqueness and inserts the account.
    pub fn commit_register(
        &mut self,
        prepared: PreparedRegistration,
        password_hash: String,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        validate_argon2id_phc(&password_hash)?;
        if self
            .username_index
            .contains_key(&prepared.canonical_username)
        {
            return Err(BackendError::AlreadyExists(
                "username already registered".into(),
            ));
        }
        if prepared
            .email
            .as_ref()
            .is_some_and(|email| self.email_index.contains(email))
        {
            return Err(BackendError::AlreadyExists(
                "email already registered".into(),
            ));
        }

        let account_id = self.next_account_id;
        self.next_account_id += 1;
        self.accounts.insert(
            account_id,
            Account {
                account_id,
                username: prepared.username,
                email: prepared.email.clone(),
                password_hash,
                role: prepared.role,
                status: AccountStatus::Active,
                suspension_reason: None,
                session_generation: 1,
                character_ids: BTreeSet::new(),
                active_character_id: None,
                created_at_ms: now_ms,
            },
        );
        self.username_index
            .insert(prepared.canonical_username, account_id);
        if let Some(email) = prepared.email {
            self.email_index.insert(email);
        }
        Ok(account_id)
    }

    /// Registers a new public account with an Argon2id password hash (inline test convenience).
    pub fn register(
        &mut self,
        username: &str,
        email: Option<&str>,
        password: &str,
        role: AccountRole,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        let prepared =
            self.prepare_register(username, email, password, role, client_key, now_ms)?;
        let hash = prepared.argon2.hash_password(password)?;
        self.commit_register(prepared, hash, now_ms)
    }

    /// Phase 1 of login (fast, under lock): enforces per-client rate limit and snapshots the stored hash
    /// without running Argon2id. Verify off-lock, then call [`Self::commit_login`].
    pub fn prepare_login(
        &mut self,
        username: &str,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<PreparedLogin> {
        self.prune(now_ms);
        let (limit, window) = (
            self.config.max_login_attempts_per_window,
            self.config.login_window_ms,
        );
        hit(
            &mut self.login_rate,
            client_key.to_owned(),
            limit,
            window,
            now_ms,
        )?;
        let canonical = username.to_ascii_lowercase();
        let found = self
            .username_index
            .get(&canonical)
            .and_then(|id| self.accounts.get(id))
            .map(|acc| (acc.account_id, acc.password_hash.clone()));
        Ok(PreparedLogin {
            account_id: found.as_ref().map(|(id, _)| *id),
            stored_hash: found.map(|(_, hash)| hash),
            argon2: self.config.argon2_params(),
        })
    }

    /// Phase 2 of login (fast, under lock): applies anti-enumeration failure/lockout/suspension
    /// checks against fresh account state, advances `session_generation`, and issues tokens.
    pub fn commit_login(
        &mut self,
        prepared: PreparedLogin,
        verified: bool,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        let window = self.config.login_window_ms;
        // Re-check current account state so a concurrent password change invalidates an in-flight verification.
        let current = prepared
            .account_id
            .and_then(|id| self.accounts.get(&id))
            .map(|acc| {
                let hash_still_matches = prepared
                    .stored_hash
                    .as_deref()
                    .is_some_and(|h| h == acc.password_hash);
                (acc.account_id, acc.status, hash_still_matches)
            });
        let Some((account_id, status, true)) = current.filter(|_| verified) else {
            if let Some(account_id) = prepared.account_id
                && self.accounts.contains_key(&account_id)
            {
                let limit = self.config.max_failed_logins_per_account;
                // Count the failure, but a wrong password always answers
                // Unauthorized: a lock that showed here would tell a known
                // account from an unknown one. The lock is enforced below,
                // once the password is right.
                let _ = hit(
                    &mut self.account_failures,
                    account_id,
                    limit,
                    window,
                    now_ms,
                );
            }
            return Err(BackendError::Unauthorized("invalid credentials".into()));
        };
        if self
            .account_failures
            .get(&account_id)
            .is_some_and(|(start, count)| {
                now_ms.saturating_sub(*start) < window
                    && *count >= self.config.max_failed_logins_per_account
            })
        {
            return Err(BackendError::RateLimited("too many failed logins".into()));
        }
        // Only the account owner learns of a suspension, and never the note.
        if status == AccountStatus::Suspended {
            return Err(BackendError::AccountSuspended("account suspended".into()));
        }
        self.account_failures.remove(&account_id);
        self.recovery_tokens
            .retain(|_, token| token.account_id != account_id);

        // Advance generation and revoke every prior session immediately (session takeover).
        self.revoke_all_sessions(account_id, now_ms);
        let acc = self
            .accounts
            .get_mut(&account_id)
            .ok_or_else(|| BackendError::NotFound("account missing".into()))?;
        acc.session_generation += 1;
        let gen_id = acc.session_generation;
        let role = acc.role;

        self.issue_tokens(account_id, role, gen_id, now_ms)
    }

    /// Authenticates credentials, advances `session_generation` (invalidating prior sessions), and issues new tokens.
    pub fn login(
        &mut self,
        username: &str,
        password: &str,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        let prepared = self.prepare_login(username, client_key, now_ms)?;
        // The same Argon2id work for unknown usernames: no timing oracle.
        let hash_to_check = match &prepared.stored_hash {
            Some(hash) => hash.clone(),
            None => self.dummy_hash()?,
        };
        let verified = prepared.argon2.verify_password(password, &hash_to_check)?;
        self.commit_login(prepared, verified, now_ms)
    }

    /// Validates a bearer access token and optional expected `session_generation` fence.
    pub fn authenticate(
        &self,
        access_token: &str,
        command_generation: Option<SessionGeneration>,
        now_ms: TimestampMs,
    ) -> BackendResult<AuthenticatedSession> {
        let provided_hash = sha256_bytes(access_token.as_bytes());
        let record = self
            .sessions_by_token_hash
            .get(&provided_hash)
            .ok_or_else(|| BackendError::Unauthorized("unknown or revoked session".into()))?;
        if !bool::from(record.token_hash.ct_eq(&provided_hash)) {
            return Err(BackendError::Unauthorized("token digest mismatch".into()));
        }
        if record.revoked_at_ms.is_some() {
            let current_gen = self
                .accounts
                .get(&record.account_id)
                .map_or(record.session_generation, |a| a.session_generation);
            if current_gen > record.session_generation {
                return Err(BackendError::SessionSuperseded {
                    expected: current_gen,
                    provided: record.session_generation,
                });
            }
            return Err(BackendError::Unauthorized("session revoked".into()));
        }
        if now_ms >= record.expires_at_ms {
            return Err(BackendError::Expired("session expired".into()));
        }
        let acc = self
            .accounts
            .get(&record.account_id)
            .ok_or_else(|| BackendError::NotFound("account missing".into()))?;
        if acc.status == AccountStatus::Suspended {
            return Err(BackendError::AccountSuspended(
                acc.suspension_reason
                    .clone()
                    .unwrap_or_else(|| "account suspended".into()),
            ));
        }
        let check_gen = command_generation.unwrap_or(record.session_generation);
        if check_gen != acc.session_generation
            || record.session_generation != acc.session_generation
        {
            return Err(BackendError::SessionSuperseded {
                expected: acc.session_generation,
                provided: check_gen,
            });
        }
        Ok(AuthenticatedSession {
            account_id: acc.account_id,
            role: acc.role,
            session_generation: acc.session_generation,
            active_character_id: acc.active_character_id,
        })
    }

    /// Refreshes a valid non-revoked session using its refresh token (rotating both tokens).
    pub fn refresh_session(
        &mut self,
        refresh_token: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        self.prune(now_ms);
        let refresh_hash = sha256_bytes(refresh_token.as_bytes());
        let Some(old_access_hash) = self.refresh_index.get(&refresh_hash).copied() else {
            // A rotated refresh token presented again means it leaked: end the chain.
            if let Some((account_id, _)) = self.retired_refresh.remove(&refresh_hash) {
                self.revoke_all_sessions(account_id, now_ms);
                return Err(BackendError::Unauthorized("refresh token reused".into()));
            }
            return Err(BackendError::Unauthorized("invalid refresh token".into()));
        };
        let (account_id, gen_id, revoked, chain_started_at_ms) = {
            let rec = self
                .sessions_by_token_hash
                .get(&old_access_hash)
                .ok_or_else(|| BackendError::Unauthorized("session missing".into()))?;
            (
                rec.account_id,
                rec.session_generation,
                rec.revoked_at_ms.is_some(),
                rec.chain_started_at_ms,
            )
        };
        if revoked {
            return Err(BackendError::Unauthorized("session already revoked".into()));
        }
        if now_ms.saturating_sub(chain_started_at_ms) >= self.config.refresh_ttl_ms {
            return Err(BackendError::Expired("refresh chain expired".into()));
        }
        let acc = self
            .accounts
            .get(&account_id)
            .ok_or_else(|| BackendError::NotFound("account missing".into()))?;
        if acc.status == AccountStatus::Suspended {
            return Err(BackendError::AccountSuspended("account suspended".into()));
        }
        if acc.session_generation != gen_id {
            return Err(BackendError::SessionSuperseded {
                expected: acc.session_generation,
                provided: gen_id,
            });
        }
        let role = acc.role;
        // The rotated session is gone, not kept revoked: refreshing never grows state.
        self.remove_session(&old_access_hash);
        self.retire_refresh(refresh_hash, account_id, now_ms)?;
        self.issue_chain(account_id, role, gen_id, now_ms, chain_started_at_ms)
    }

    /// Logs out a single session by access token.
    pub fn logout(&mut self, access_token: &str, now_ms: TimestampMs) -> BackendResult<()> {
        self.prune(now_ms);
        let hash = sha256_bytes(access_token.as_bytes());
        if !self.sessions_by_token_hash.contains_key(&hash) {
            return Err(BackendError::Unauthorized("session not found".into()));
        }
        self.remove_session(&hash);
        Ok(())
    }

    /// Revokes every active session for an account.
    ///
    /// Revoked records stay until they expire so a superseded token is told
    /// apart from an unknown one; only this account's records are visited.
    pub fn revoke_all_sessions(&mut self, account_id: AccountId, now_ms: TimestampMs) {
        let hashes: Vec<[u8; 32]> = self
            .sessions_by_account
            .get(&account_id)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();
        for hash in hashes {
            if let Some(rec) = self.sessions_by_token_hash.get_mut(&hash)
                && rec.revoked_at_ms.is_none()
            {
                rec.revoked_at_ms = Some(now_ms);
                let refresh = rec.refresh_token_hash;
                self.refresh_index.remove(&refresh);
            }
        }
    }

    /// Issues a time-limited one-time password recovery token, to be
    /// delivered out of band. Unknown usernames return `None` so the caller
    /// answers both cases alike (no enumeration). One token per account is
    /// live at a time; a new one replaces it.
    pub fn start_password_recovery(
        &mut self,
        username: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<Option<String>> {
        self.prune(now_ms);
        let canonical = username.to_ascii_lowercase();
        let Some(account_id) = self.username_index.get(&canonical).copied() else {
            return Ok(None);
        };
        let (limit, window) = (
            self.config.max_recoveries_per_window,
            self.config.login_window_ms,
        );
        hit(&mut self.recovery_rate, account_id, limit, window, now_ms)?;
        self.recovery_tokens
            .retain(|_, token| token.account_id != account_id);
        let token = random_token_hex()?;
        let hash = sha256_bytes(token.as_bytes());
        self.recovery_tokens.insert(
            hash,
            RecoveryToken {
                account_id,
                token_hash: hash,
                expires_at_ms: now_ms.saturating_add(self.config.recovery_ttl_ms),
                used: false,
            },
        );
        Ok(Some(token))
    }

    /// Phase 1 of password recovery (fast, under lock): validates password policy and checks that
    /// the recovery token is live without consuming it yet.
    pub fn prepare_password_recovery(
        &mut self,
        recovery_token: &str,
        new_password: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<PreparedPasswordRecovery> {
        self.prune(now_ms);
        validate_password(new_password)?;
        let hash = sha256_bytes(recovery_token.as_bytes());
        let rec = self
            .recovery_tokens
            .get(&hash)
            .ok_or_else(|| BackendError::Unauthorized("invalid recovery token".into()))?;
        if rec.used || now_ms >= rec.expires_at_ms || !bool::from(rec.token_hash.ct_eq(&hash)) {
            return Err(BackendError::Expired(
                "recovery token expired or used".into(),
            ));
        }
        Ok(PreparedPasswordRecovery {
            account_id: rec.account_id,
            token_hash: hash,
            argon2: self.config.argon2_params(),
        })
    }

    /// Phase 2 of password recovery (fast, under lock): re-validates and consumes the recovery
    /// token, stores `new_password_hash`, advances `session_generation`, and revokes all sessions.
    pub fn commit_password_recovery(
        &mut self,
        prepared: PreparedPasswordRecovery,
        new_password_hash: String,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        validate_argon2id_phc(&new_password_hash)?;
        let account_id = {
            let rec = self
                .recovery_tokens
                .get_mut(&prepared.token_hash)
                .ok_or_else(|| BackendError::Unauthorized("invalid recovery token".into()))?;
            if rec.used
                || now_ms >= rec.expires_at_ms
                || !bool::from(rec.token_hash.ct_eq(&prepared.token_hash))
                || rec.account_id != prepared.account_id
            {
                return Err(BackendError::Expired(
                    "recovery token expired or used".into(),
                ));
            }
            rec.used = true;
            rec.account_id
        };

        self.revoke_all_sessions(account_id, now_ms);
        self.recovery_tokens
            .retain(|_, token| token.account_id != account_id);
        let acc = self
            .accounts
            .get_mut(&account_id)
            .ok_or_else(|| BackendError::NotFound("account missing".into()))?;
        acc.password_hash = new_password_hash;
        acc.session_generation += 1;
        Ok(account_id)
    }

    /// Completes password recovery, rehashes with Argon2id, and revokes all existing sessions.
    pub fn complete_password_recovery(
        &mut self,
        recovery_token: &str,
        new_password: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        let prepared = self.prepare_password_recovery(recovery_token, new_password, now_ms)?;
        let new_hash = prepared.argon2.hash_password(new_password)?;
        self.commit_password_recovery(prepared, new_hash, now_ms)
    }

    /// Suspends or reinstates an account (revoking all sessions upon suspension).
    pub fn set_suspension(
        &mut self,
        account_id: AccountId,
        suspended: bool,
        reason: Option<String>,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let acc = self
            .accounts
            .get_mut(&account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?;
        if suspended {
            acc.status = AccountStatus::Suspended;
            acc.suspension_reason = reason;
            acc.session_generation += 1;
            self.revoke_all_sessions(account_id, now_ms);
        } else {
            acc.status = AccountStatus::Active;
            acc.suspension_reason = None;
        }
        Ok(())
    }

    /// Attaches a newly created character to its owning account up to `max_characters_per_account`.
    pub fn attach_character(
        &mut self,
        account_id: AccountId,
        character_id: CharacterId,
    ) -> BackendResult<()> {
        let acc = self
            .accounts
            .get_mut(&account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?;
        if acc.character_ids.len() >= self.config.max_characters_per_account {
            return Err(BackendError::InvalidState(format!(
                "account {} reached character limit ({})",
                account_id, self.config.max_characters_per_account
            )));
        }
        acc.character_ids.insert(character_id);
        if acc.active_character_id.is_none() {
            acc.active_character_id = Some(character_id);
        }
        Ok(())
    }

    /// Selects an owned character as the account's active character.
    pub fn select_character(
        &mut self,
        account_id: AccountId,
        character_id: CharacterId,
    ) -> BackendResult<()> {
        let acc = self
            .accounts
            .get_mut(&account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?;
        if !acc.character_ids.contains(&character_id) {
            return Err(BackendError::PermissionDenied(format!(
                "character {character_id} does not belong to account {account_id}"
            )));
        }
        acc.active_character_id = Some(character_id);
        Ok(())
    }

    /// Verifies that a character belongs to the authenticated account and generation is current.
    pub fn verify_character_owner(
        &self,
        account_id: AccountId,
        session_generation: SessionGeneration,
        character_id: CharacterId,
    ) -> BackendResult<()> {
        let acc = self
            .accounts
            .get(&account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?;
        if acc.status == AccountStatus::Suspended {
            return Err(BackendError::AccountSuspended("account suspended".into()));
        }
        if acc.session_generation != session_generation {
            return Err(BackendError::SessionSuperseded {
                expected: acc.session_generation,
                provided: session_generation,
            });
        }
        if !acc.character_ids.contains(&character_id) {
            return Err(BackendError::PermissionDenied(format!(
                "account {account_id} does not own character {character_id}"
            )));
        }
        Ok(())
    }

    pub fn get_account(&self, account_id: AccountId) -> Option<&Account> {
        self.accounts.get(&account_id)
    }

    /// Session records held, revoked ones included (bounded per account).
    pub fn session_record_count(&self) -> usize {
        self.sessions_by_token_hash.len()
    }

    pub fn active_session_count(&self, now_ms: TimestampMs) -> usize {
        self.sessions_by_token_hash
            .values()
            .filter(|s| s.revoked_at_ms.is_none() && now_ms < s.expires_at_ms)
            .count()
    }

    fn issue_tokens(
        &mut self,
        account_id: AccountId,
        role: AccountRole,
        session_generation: SessionGeneration,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        self.issue_chain(account_id, role, session_generation, now_ms, now_ms)
    }

    fn issue_chain(
        &mut self,
        account_id: AccountId,
        role: AccountRole,
        session_generation: SessionGeneration,
        now_ms: TimestampMs,
        chain_started_at_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        self.cap_account_sessions(account_id);
        let access_token = random_token_hex()?;
        let refresh_token = random_token_hex()?;
        let token_hash = sha256_bytes(access_token.as_bytes());
        let refresh_token_hash = sha256_bytes(refresh_token.as_bytes());
        let session_id = Uuid128::random_v4()?;
        let expires_at_ms = now_ms.saturating_add(self.config.session_ttl_ms);

        self.sessions_by_token_hash.insert(
            token_hash,
            SessionRecord {
                session_id,
                account_id,
                token_hash,
                refresh_token_hash,
                session_generation,
                issued_at_ms: now_ms,
                expires_at_ms,
                revoked_at_ms: None,
                chain_started_at_ms,
            },
        );
        self.sessions_by_account
            .entry(account_id)
            .or_default()
            .insert(token_hash);
        self.refresh_index.insert(refresh_token_hash, token_hash);

        Ok(IssuedSession {
            session_id,
            account_id,
            role,
            session_generation,
            access_token,
            refresh_token,
            expires_at_ms,
        })
    }

    /// Keep at most `max_sessions_per_account - 1` records before issuing one,
    /// dropping revoked records first, then the oldest.
    fn cap_account_sessions(&mut self, account_id: AccountId) {
        let keep = self.config.max_sessions_per_account.max(1) - 1;
        let Some(set) = self.sessions_by_account.get(&account_id) else {
            return;
        };
        if set.len() <= keep {
            return;
        }
        let mut records: Vec<(bool, TimestampMs, [u8; 32])> = set
            .iter()
            .filter_map(|hash| self.sessions_by_token_hash.get(hash))
            .map(|rec| {
                (
                    rec.revoked_at_ms.is_none(),
                    rec.issued_at_ms,
                    rec.token_hash,
                )
            })
            .collect();
        // Revoked (false) sort first, then oldest first.
        records.sort_unstable();
        let excess = records.len().saturating_sub(keep);
        for (_, _, hash) in records.into_iter().take(excess) {
            self.remove_session(&hash);
        }
    }

    fn remove_session(&mut self, token_hash: &[u8; 32]) {
        if let Some(rec) = self.sessions_by_token_hash.remove(token_hash) {
            self.refresh_index.remove(&rec.refresh_token_hash);
            if let Some(set) = self.sessions_by_account.get_mut(&rec.account_id) {
                set.remove(token_hash);
                if set.is_empty() {
                    self.sessions_by_account.remove(&rec.account_id);
                }
            }
        }
    }

    fn retire_refresh(
        &mut self,
        refresh_hash: [u8; 32],
        account_id: AccountId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        if self.retired_refresh.len() >= MAX_TRACKED_KEYS {
            return Err(BackendError::RateLimited(
                "refresh capacity saturated".into(),
            ));
        }
        self.retired_refresh
            .insert(refresh_hash, (account_id, now_ms));
        Ok(())
    }

    /// Sweep expired sessions, retired refresh hashes, used or expired
    /// recovery tokens and stale rate windows, at most once per interval.
    fn prune(&mut self, now_ms: TimestampMs) {
        if now_ms.saturating_sub(self.last_prune_ms) < PRUNE_INTERVAL_MS {
            return;
        }
        self.last_prune_ms = now_ms;
        let ttl = self.config.session_ttl_ms;
        let refresh_ttl = self.config.refresh_ttl_ms;
        // A live record stays while its refresh chain can still rotate, even
        // after its access token expired; a revoked one stays one session TTL
        // so a superseded token is still reported as superseded.
        let stale: Vec<[u8; 32]> = self
            .sessions_by_token_hash
            .values()
            .filter(|rec| match rec.revoked_at_ms {
                Some(at) => now_ms.saturating_sub(at) >= ttl,
                None => now_ms.saturating_sub(rec.chain_started_at_ms) >= refresh_ttl,
            })
            .map(|rec| rec.token_hash)
            .collect();
        for hash in stale {
            self.remove_session(&hash);
        }
        self.retired_refresh
            .retain(|_, (_, at)| now_ms.saturating_sub(*at) < refresh_ttl);
        self.recovery_tokens
            .retain(|_, token| !token.used && now_ms < token.expires_at_ms);
        let window = self.config.login_window_ms;
        let fresh = |(start, _): &mut (TimestampMs, u32)| now_ms.saturating_sub(*start) < window;
        self.login_rate.retain(|_, entry| fresh(entry));
        self.register_rate.retain(|_, entry| fresh(entry));
        self.account_failures.retain(|_, entry| fresh(entry));
        self.recovery_rate.retain(|_, entry| fresh(entry));
    }
}

/// Count one attempt in a fixed window; refuse past `limit`, and refuse new
/// keys once `MAX_TRACKED_KEYS` are tracked (stale ones are pruned first).
fn hit<K: Ord>(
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

fn validate_username(username: &str) -> BackendResult<()> {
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
fn validate_email(email: &str) -> BackendResult<String> {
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

fn validate_password(password: &str) -> BackendResult<()> {
    if !(8..=128).contains(&password.len()) {
        return Err(BackendError::InvalidInput(
            "password must be 8..=128 characters".into(),
        ));
    }
    Ok(())
}

fn validate_argon2id_phc(phc: &str) -> BackendResult<()> {
    if !phc.starts_with("$argon2id$") {
        return Err(BackendError::InvalidState(
            "password hash must be an argon2id PHC string".into(),
        ));
    }
    PasswordHash::new(phc)
        .map_err(|e| BackendError::InvalidState(format!("invalid argon2id PHC hash: {e}")))?;
    Ok(())
}
