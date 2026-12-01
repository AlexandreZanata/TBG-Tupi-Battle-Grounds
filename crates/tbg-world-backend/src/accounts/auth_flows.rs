//! Account registration and login prepare/commit flows with anti-enumeration guards (`BE014`).

use std::collections::BTreeSet;

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, TimestampMs, random_token_hex};

use super::AccountService;
use super::types::{
    Account, AccountRole, AccountStatus, IssuedSession, PreparedLogin, PreparedRegistration,
};
use super::validation::{
    hit, validate_argon2id_phc, validate_email, validate_password, validate_username,
};

impl AccountService {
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
}
