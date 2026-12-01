//! Bearer session authentication, refresh-token rotation, reuse revocation, and capping (`BE014`, `C010`).

use subtle::ConstantTimeEq;

use crate::error::{BackendError, BackendResult};
use crate::ids::{
    AccountId, SessionGeneration, TimestampMs, Uuid128, random_token_hex, sha256_bytes,
};

use super::AccountService;
use super::types::{
    AccountRole, AccountStatus, AuthenticatedSession, IssuedSession, SessionRecord,
};
use super::validation::MAX_TRACKED_KEYS;

impl AccountService {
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

    pub(super) fn issue_tokens(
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

    pub(super) fn remove_session(&mut self, token_hash: &[u8; 32]) {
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
}
