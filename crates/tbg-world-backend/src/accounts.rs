//! Public accounts, Argon2id authentication, session lifecycle, roles, suspension, and session takeover.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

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
#[derive(Debug, Clone)]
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
}

/// Returned once to the caller upon login or refresh; never persisted in plaintext.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedSession {
    pub session_id: SessionId,
    pub account_id: AccountId,
    pub role: AccountRole,
    pub session_generation: SessionGeneration,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_ms: TimestampMs,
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

/// Argon2id parameters (OWASP production default vs fast deterministic test profile).
#[derive(Debug, Clone, Copy)]
pub struct AuthConfig {
    pub argon2_m_cost_kib: u32,
    pub argon2_t_cost: u32,
    pub argon2_p_cost: u32,
    pub session_ttl_ms: u64,
    pub recovery_ttl_ms: u64,
    pub max_characters_per_account: usize,
    pub max_login_attempts_per_window: u32,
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
            recovery_ttl_ms: 15 * 60 * 1_000,
            max_characters_per_account: 4,
            max_login_attempts_per_window: 10,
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
            recovery_ttl_ms: 15 * 60 * 1_000,
            max_characters_per_account: 4,
            max_login_attempts_per_window: 10,
            login_window_ms: 60_000,
        }
    }

    fn build_argon2(&self) -> BackendResult<Argon2<'static>> {
        let params = Params::new(
            self.argon2_m_cost_kib,
            self.argon2_t_cost,
            self.argon2_p_cost,
            None,
        )
        .map_err(|e| BackendError::InvalidState(format!("invalid argon2 params: {e}")))?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }
}

/// Account & session service enforcing Argon2id, concurrency limits, rate limits, and takeover fencing.
#[derive(Debug, Clone)]
pub struct AccountService {
    config: AuthConfig,
    hash_limiter: Arc<Semaphore>,
    next_account_id: AccountId,
    accounts: BTreeMap<AccountId, Account>,
    username_index: BTreeMap<String, AccountId>,
    sessions_by_token_hash: BTreeMap<[u8; 32], SessionRecord>,
    refresh_index: BTreeMap<[u8; 32], [u8; 32]>,
    recovery_tokens: BTreeMap<[u8; 32], RecoveryToken>,
    login_rate: BTreeMap<String, (TimestampMs, u32)>,
}

impl AccountService {
    pub fn new(config: AuthConfig, max_concurrent_hashes: usize) -> Self {
        Self {
            config,
            hash_limiter: Arc::new(Semaphore::new(max_concurrent_hashes.max(1))),
            next_account_id: 1,
            accounts: BTreeMap::new(),
            username_index: BTreeMap::new(),
            sessions_by_token_hash: BTreeMap::new(),
            refresh_index: BTreeMap::new(),
            recovery_tokens: BTreeMap::new(),
            login_rate: BTreeMap::new(),
        }
    }

    /// Registers a new public account with an Argon2id password hash.
    pub fn register(
        &mut self,
        username: &str,
        email: Option<&str>,
        password: &str,
        role: AccountRole,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        validate_username(username)?;
        validate_password(password)?;
        let canonical = username.to_ascii_lowercase();
        if self.username_index.contains_key(&canonical) {
            return Err(BackendError::AlreadyExists(format!(
                "username {username} already registered"
            )));
        }

        let _permit = self
            .hash_limiter
            .try_acquire()
            .map_err(|_| BackendError::RateLimited("auth hashing capacity saturated".into()))?;
        let argon2 = self.config.build_argon2()?;
        let hash = argon2
            .hash_password(password.as_bytes())
            .map_err(|e| BackendError::InvalidState(format!("argon2 hash failure: {e}")))?
            .to_string();

        let account_id = self.next_account_id;
        self.next_account_id += 1;
        self.accounts.insert(
            account_id,
            Account {
                account_id,
                username: username.to_string(),
                email: email.map(ToString::to_string),
                password_hash: hash,
                role,
                status: AccountStatus::Active,
                suspension_reason: None,
                session_generation: 1,
                character_ids: BTreeSet::new(),
                active_character_id: None,
                created_at_ms: now_ms,
            },
        );
        self.username_index.insert(canonical, account_id);
        Ok(account_id)
    }

    /// Authenticates credentials, advances `session_generation` (invalidating prior sessions), and issues new tokens.
    pub fn login(
        &mut self,
        username: &str,
        password: &str,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        self.enforce_login_rate(client_key, now_ms)?;
        let canonical = username.to_ascii_lowercase();
        let account_id = *self
            .username_index
            .get(&canonical)
            .ok_or_else(|| BackendError::Unauthorized("invalid credentials".into()))?;

        let (stored_hash, status, suspension_reason) = {
            let acc = &self.accounts[&account_id];
            (
                acc.password_hash.clone(),
                acc.status,
                acc.suspension_reason.clone(),
            )
        };
        if status == AccountStatus::Suspended {
            return Err(BackendError::AccountSuspended(
                suspension_reason.unwrap_or_else(|| "account suspended".into()),
            ));
        }

        {
            let _permit = self.hash_limiter.try_acquire().map_err(|_| {
                BackendError::RateLimited("auth verification capacity saturated".into())
            })?;
            let parsed = PasswordHash::new(&stored_hash)
                .map_err(|e| BackendError::InvalidState(format!("stored hash corrupt: {e}")))?;
            self.config
                .build_argon2()?
                .verify_password(password.as_bytes(), &parsed)
                .map_err(|_| BackendError::Unauthorized("invalid credentials".into()))?;
        }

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
        let refresh_hash = sha256_bytes(refresh_token.as_bytes());
        let old_access_hash = *self
            .refresh_index
            .get(&refresh_hash)
            .ok_or_else(|| BackendError::Unauthorized("invalid refresh token".into()))?;
        let (account_id, gen_id, revoked) = {
            let rec = self
                .sessions_by_token_hash
                .get(&old_access_hash)
                .ok_or_else(|| BackendError::Unauthorized("session missing".into()))?;
            (
                rec.account_id,
                rec.session_generation,
                rec.revoked_at_ms.is_some(),
            )
        };
        if revoked {
            return Err(BackendError::Unauthorized("session already revoked".into()));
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
        if let Some(old) = self.sessions_by_token_hash.get_mut(&old_access_hash) {
            old.revoked_at_ms = Some(now_ms);
        }
        self.refresh_index.remove(&refresh_hash);
        self.issue_tokens(account_id, role, gen_id, now_ms)
    }

    /// Logs out a single session by access token.
    pub fn logout(&mut self, access_token: &str, now_ms: TimestampMs) -> BackendResult<()> {
        let hash = sha256_bytes(access_token.as_bytes());
        let rec = self
            .sessions_by_token_hash
            .get_mut(&hash)
            .ok_or_else(|| BackendError::Unauthorized("session not found".into()))?;
        rec.revoked_at_ms = Some(now_ms);
        self.refresh_index.remove(&rec.refresh_token_hash);
        Ok(())
    }

    /// Revokes every active session for an account.
    pub fn revoke_all_sessions(&mut self, account_id: AccountId, now_ms: TimestampMs) {
        let mut to_remove_refresh = Vec::new();
        for rec in self.sessions_by_token_hash.values_mut() {
            if rec.account_id == account_id && rec.revoked_at_ms.is_none() {
                rec.revoked_at_ms = Some(now_ms);
                to_remove_refresh.push(rec.refresh_token_hash);
            }
        }
        for rh in to_remove_refresh {
            self.refresh_index.remove(&rh);
        }
    }

    /// Issues a time-limited one-time password recovery token.
    pub fn start_password_recovery(
        &mut self,
        username: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<String> {
        let canonical = username.to_ascii_lowercase();
        let account_id = *self
            .username_index
            .get(&canonical)
            .ok_or_else(|| BackendError::NotFound("account not found".into()))?;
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
        Ok(token)
    }

    /// Completes password recovery, rehashes with Argon2id, and revokes all existing sessions.
    pub fn complete_password_recovery(
        &mut self,
        recovery_token: &str,
        new_password: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        validate_password(new_password)?;
        let hash = sha256_bytes(recovery_token.as_bytes());
        let account_id = {
            let rec = self
                .recovery_tokens
                .get_mut(&hash)
                .ok_or_else(|| BackendError::Unauthorized("invalid recovery token".into()))?;
            if rec.used || now_ms >= rec.expires_at_ms || !bool::from(rec.token_hash.ct_eq(&hash)) {
                return Err(BackendError::Expired(
                    "recovery token expired or used".into(),
                ));
            }
            rec.used = true;
            rec.account_id
        };

        let new_hash = self
            .config
            .build_argon2()?
            .hash_password(new_password.as_bytes())
            .map_err(|e| BackendError::InvalidState(format!("argon2 hash failure: {e}")))?
            .to_string();

        self.revoke_all_sessions(account_id, now_ms);
        let acc = self
            .accounts
            .get_mut(&account_id)
            .ok_or_else(|| BackendError::NotFound("account missing".into()))?;
        acc.password_hash = new_hash;
        acc.session_generation += 1;
        Ok(account_id)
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
            },
        );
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

    fn enforce_login_rate(&mut self, client_key: &str, now_ms: TimestampMs) -> BackendResult<()> {
        let entry = self
            .login_rate
            .entry(client_key.to_string())
            .or_insert((now_ms, 0));
        if now_ms.saturating_sub(entry.0) >= self.config.login_window_ms {
            *entry = (now_ms, 1);
            return Ok(());
        }
        if entry.1 >= self.config.max_login_attempts_per_window {
            return Err(BackendError::RateLimited("too many login attempts".into()));
        }
        entry.1 += 1;
        Ok(())
    }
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

fn validate_password(password: &str) -> BackendResult<()> {
    if !(8..=128).contains(&password.len()) {
        return Err(BackendError::InvalidInput(
            "password must be 8..=128 characters".into(),
        ));
    }
    Ok(())
}
