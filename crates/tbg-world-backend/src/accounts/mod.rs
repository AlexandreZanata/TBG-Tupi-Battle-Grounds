//! Authoritative account, session, role, and character-ownership service façade (`BE014`, `C010`).

mod auth_flows;
mod recovery;
mod sessions;
mod types;
mod validation;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, SessionGeneration, TimestampMs};

use types::RecoveryToken;
pub use types::{
    Account, AccountRole, AccountStatus, Argon2Params, AuthConfig, AuthenticatedSession,
    IssuedSession, PreparedLogin, PreparedPasswordRecovery, PreparedRegistration, SessionRecord,
};
use validation::{PRUNE_INTERVAL_MS, RateMap};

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

    /// Returns the account currently owning `character_id`, if any.
    pub fn owner_of_character(&self, character_id: CharacterId) -> Option<AccountId> {
        self.accounts
            .values()
            .find(|acc| acc.character_ids.contains(&character_id))
            .map(|acc| acc.account_id)
    }

    /// Hydrates a durable account row loaded from PostgreSQL on worker startup (`BE25` F3).
    pub fn hydrate_account(&mut self, account: Account) {
        let lower_user = account.username.to_ascii_lowercase();
        self.username_index.insert(lower_user, account.account_id);
        if let Some(ref email) = account.email {
            self.email_index.insert(email.to_ascii_lowercase());
        }
        if self.next_account_id <= account.account_id {
            self.next_account_id = account.account_id.saturating_add(1);
        }
        self.accounts.insert(account.account_id, account);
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

    /// Sweep expired sessions, retired refresh hashes, used or expired
    /// recovery tokens and stale rate windows, at most once per interval.
    pub(super) fn prune(&mut self, now_ms: TimestampMs) {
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
