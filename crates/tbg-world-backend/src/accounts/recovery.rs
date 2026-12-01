//! Time-limited password recovery prepare/commit flows with anti-enumeration (`BE014`).

use subtle::ConstantTimeEq;

use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, TimestampMs, random_token_hex, sha256_bytes};

use super::AccountService;
use super::types::{PreparedPasswordRecovery, RecoveryToken};
use super::validation::{hit, validate_argon2id_phc, validate_password};

impl AccountService {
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
}
