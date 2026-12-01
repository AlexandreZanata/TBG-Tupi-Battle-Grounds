//! Bounded off-lock Argon2id blocking pool separating prepare, hash/verify, and commit (`BE014`).
//!
//! Engine mutex guards are held only for fast in-memory prepare and commit phases; CPU/RAM-heavy
//! Argon2id hashing and verification execute on Tokio's blocking pool under a bounded semaphore.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::Semaphore;

use crate::accounts::{AccountRole, Argon2Params, IssuedSession};
use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, TimestampMs, random_token_hex};

/// Default concurrent Argon2id jobs on a 4-vCPU single VPS (~78 MiB peak working set at 19 MiB each).
pub const DEFAULT_MAX_CONCURRENT_ARGON2: usize = 4;

/// Off-lock Argon2id hashing and verification coordinator with bounded concurrency (`BE014`).
#[derive(Clone)]
pub struct Argon2Pool {
    semaphore: Arc<Semaphore>,
    max_concurrency: usize,
    active_jobs: Arc<AtomicUsize>,
    peak_active_jobs: Arc<AtomicUsize>,
    /// Cached dummy PHC hashes keyed by `(m, t, p)` computed off-lock for constant-work unknown-user logins.
    dummy_hashes: Arc<Mutex<BTreeMap<(u32, u32, u32), String>>>,
}

impl fmt::Debug for Argon2Pool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Argon2Pool")
            .field("max_concurrency", &self.max_concurrency)
            .field("available_permits", &self.semaphore.available_permits())
            .field("active_jobs", &self.active_jobs())
            .field("peak_active_jobs", &self.peak_active_jobs())
            .finish_non_exhaustive()
    }
}

impl Default for Argon2Pool {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CONCURRENT_ARGON2)
    }
}

impl Argon2Pool {
    /// Creates an Argon2id worker pool allowing at most `max_concurrency` concurrent hashes (`>= 1`).
    pub fn new(max_concurrency: usize) -> Self {
        let cap = max_concurrency.max(1);
        Self {
            semaphore: Arc::new(Semaphore::new(cap)),
            max_concurrency: cap,
            active_jobs: Arc::new(AtomicUsize::new(0)),
            peak_active_jobs: Arc::new(AtomicUsize::new(0)),
            dummy_hashes: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    pub const fn max_concurrency(&self) -> usize {
        self.max_concurrency
    }

    pub fn available_permits(&self) -> usize {
        self.semaphore.available_permits()
    }

    pub fn active_jobs(&self) -> usize {
        self.active_jobs.load(Ordering::Acquire)
    }

    pub fn peak_active_jobs(&self) -> usize {
        self.peak_active_jobs.load(Ordering::Acquire)
    }

    /// Runs `Argon2Params::hash_password` on the blocking pool under the bounded semaphore.
    pub async fn hash_password(
        &self,
        params: Argon2Params,
        password: String,
    ) -> BackendResult<String> {
        self.run_blocking(move || params.hash_password(&password))
            .await
    }

    /// Verifies `password` against `stored_hash` (or an off-lock dummy hash of matching cost when
    /// `stored_hash` is `None`) on the blocking pool under the bounded semaphore.
    pub async fn verify_password(
        &self,
        params: Argon2Params,
        password: String,
        stored_hash: Option<String>,
    ) -> BackendResult<bool> {
        let target_hash = match stored_hash {
            Some(hash) => hash,
            None => self.dummy_hash_for(params).await?,
        };
        self.run_blocking(move || params.verify_password(&password, &target_hash))
            .await
    }

    /// Registers an account by preparing under the engine lock, hashing off-lock, and committing under the lock.
    #[allow(clippy::too_many_arguments)]
    pub async fn register_account(
        &self,
        engine: &Arc<Mutex<BackendEngine>>,
        username: &str,
        email: Option<&str>,
        password: String,
        role: AccountRole,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        let prepared = {
            let mut guard = lock_engine(engine)?;
            guard.last_observed_ms = guard.last_observed_ms.max(now_ms);
            guard
                .accounts
                .prepare_register(username, email, &password, role, client_key, now_ms)?
        };
        let hash = self
            .hash_password(prepared.argon2_params(), password)
            .await?;
        let mut guard = lock_engine(engine)?;
        guard.last_observed_ms = guard.last_observed_ms.max(now_ms);
        guard.accounts.commit_register(prepared, hash, now_ms)
    }

    /// Logs in by preparing under the engine lock, verifying off-lock, and committing under the lock.
    pub async fn login(
        &self,
        engine: &Arc<Mutex<BackendEngine>>,
        username: &str,
        password: String,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        let prepared = {
            let mut guard = lock_engine(engine)?;
            guard.last_observed_ms = guard.last_observed_ms.max(now_ms);
            match guard.accounts.prepare_login(username, client_key, now_ms) {
                Ok(p) => p,
                Err(e) => {
                    record_login_error_metric(&mut guard, &e);
                    return Err(e);
                }
            }
        };
        let verified = self
            .verify_password(
                prepared.argon2_params(),
                password,
                prepared.stored_hash().map(str::to_owned),
            )
            .await?;
        let mut guard = lock_engine(engine)?;
        guard.last_observed_ms = guard.last_observed_ms.max(now_ms);
        match guard.accounts.commit_login(prepared, verified, now_ms) {
            Ok(session) => Ok(session),
            Err(e) => {
                record_login_error_metric(&mut guard, &e);
                Err(e)
            }
        }
    }

    /// Completes password recovery by preparing under lock, hashing off-lock, and committing under lock.
    pub async fn complete_password_recovery(
        &self,
        engine: &Arc<Mutex<BackendEngine>>,
        recovery_token: &str,
        new_password: String,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        let prepared = {
            let mut guard = lock_engine(engine)?;
            guard.last_observed_ms = guard.last_observed_ms.max(now_ms);
            guard
                .accounts
                .prepare_password_recovery(recovery_token, &new_password, now_ms)?
        };
        let new_hash = self
            .hash_password(prepared.argon2_params(), new_password)
            .await?;
        let mut guard = lock_engine(engine)?;
        guard.last_observed_ms = guard.last_observed_ms.max(now_ms);
        guard
            .accounts
            .commit_password_recovery(prepared, new_hash, now_ms)
    }

    async fn dummy_hash_for(&self, params: Argon2Params) -> BackendResult<String> {
        let key = params.key();
        if let Ok(cache) = self.dummy_hashes.lock()
            && let Some(existing) = cache.get(&key)
        {
            return Ok(existing.clone());
        }
        let generated = self
            .run_blocking(move || params.hash_password(&random_token_hex()?))
            .await?;
        if let Ok(mut cache) = self.dummy_hashes.lock() {
            let entry = cache.entry(key).or_insert_with(|| generated.clone());
            return Ok(entry.clone());
        }
        Ok(generated)
    }

    async fn run_blocking<T, F>(&self, job: F) -> BackendResult<T>
    where
        T: Send + 'static,
        F: FnOnce() -> BackendResult<T> + Send + 'static,
    {
        let permit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| BackendError::InvalidState("argon2 semaphore closed".into()))?;
        let active = self.active_jobs.clone();
        let peak = self.peak_active_jobs.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let _tracker = ActiveJobGuard::enter(active, peak);
            job()
        })
        .await
        .map_err(|e| BackendError::InvalidState(format!("argon2 blocking task failed: {e}")))?
    }
}

struct ActiveJobGuard {
    active: Arc<AtomicUsize>,
}

impl ActiveJobGuard {
    fn enter(active: Arc<AtomicUsize>, peak: Arc<AtomicUsize>) -> Self {
        let current = active.fetch_add(1, Ordering::AcqRel) + 1;
        peak.fetch_max(current, Ordering::AcqRel);
        Self { active }
    }
}

impl Drop for ActiveJobGuard {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::AcqRel);
    }
}

fn lock_engine(engine: &Arc<Mutex<BackendEngine>>) -> BackendResult<MutexGuard<'_, BackendEngine>> {
    engine
        .lock()
        .map_err(|_| BackendError::InvalidState("engine mutex poisoned".into()))
}

fn record_login_error_metric(engine: &mut BackendEngine, err: &BackendError) {
    if matches!(err, BackendError::RateLimited(_)) {
        engine.metrics.rate_limited_total += 1;
    } else {
        engine.metrics.auth_failures_total += 1;
    }
}
