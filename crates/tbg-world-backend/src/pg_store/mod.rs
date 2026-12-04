//! Bounded PostgreSQL runtime pool, guarded transactions, health probe, and durable adapters (`BE012`, `BE013`, `BE25` F3).

pub mod accounts;
pub mod commerce;
pub mod fencing;
pub mod hydrate;
pub mod monetary;
pub mod outbox_sweepers;
pub mod receipts;
pub mod wallet;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;
use tokio_postgres::{Client, IsolationLevel, NoTls, Transaction, error::SqlState};

use crate::error::{BackendError, BackendResult};
use crate::ids::WorldId;
use crate::observability::LatencyWindow;

/// Default max connections per worker slot (`BE24` §3.1: dual-slot peak <= 32 < PG max 100).
pub const DEFAULT_PG_POOL_MAX_SIZE: usize = 16;
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(3);
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Pool configuration for a worker or gateway runtime connection (`tbg_origins_runtime`).
#[derive(Clone)]
pub struct PgPoolConfig {
    pub dsn: String,
    pub max_size: usize,
    pub connect_timeout: Duration,
    pub acquire_timeout: Duration,
    pub world_id: WorldId,
}

impl std::fmt::Debug for PgPoolConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgPoolConfig")
            .field("dsn", &"<redacted>")
            .field("max_size", &self.max_size)
            .field("world_id", &self.world_id)
            .finish()
    }
}

impl PgPoolConfig {
    pub fn new(dsn: impl Into<String>, world_id: WorldId) -> Self {
        Self {
            dsn: dsn.into(),
            max_size: DEFAULT_PG_POOL_MAX_SIZE,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
            world_id,
        }
    }

    pub fn with_max_size(mut self, max_size: usize) -> Self {
        self.max_size = max_size.clamp(1, 32);
        self
    }
}

/// Real SQL pool metrics snapshot (`BE24` §4.4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PgPoolMetrics {
    pub in_use: usize,
    pub max_size: usize,
    pub wait_us_p99: u64,
    pub available: bool,
}

/// Bounded asynchronous PostgreSQL connection pool with fail-closed availability tracking.
#[derive(Clone)]
pub struct PgBackendStore {
    config: Arc<PgPoolConfig>,
    permits: Arc<Semaphore>,
    idle: Arc<Mutex<Vec<Client>>>,
    in_use: Arc<AtomicUsize>,
    db_available: Arc<AtomicBool>,
    wait_latencies: Arc<Mutex<LatencyWindow>>,
}

impl std::fmt::Debug for PgBackendStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgBackendStore")
            .field("world_id", &self.config.world_id)
            .field("max_size", &self.config.max_size)
            .field("in_use", &self.in_use.load(Ordering::Relaxed))
            .field("available", &self.db_available.load(Ordering::Relaxed))
            .finish()
    }
}

/// RAII checked-out PostgreSQL client that returns cleanly to the idle pool on drop.
pub struct PooledConn {
    client: Option<Client>,
    idle: Arc<Mutex<Vec<Client>>>,
    in_use: Arc<AtomicUsize>,
    _permit: OwnedSemaphorePermit,
}

impl PooledConn {
    pub fn client(&self) -> &Client {
        self.client.as_ref().expect("pooled client active")
    }

    pub fn client_mut(&mut self) -> &mut Client {
        self.client.as_mut().expect("pooled client active")
    }

    /// Discards this connection on drop (used after uncertain commit/protocol errors).
    pub fn discard(&mut self) {
        self.client = None;
    }
}

impl Drop for PooledConn {
    fn drop(&mut self) {
        self.in_use.fetch_sub(1, Ordering::Relaxed);
        if let Some(client) = self.client.take()
            && !client.is_closed()
            && let Ok(mut guard) = self.idle.try_lock()
        {
            guard.push(client);
        }
    }
}

impl PgBackendStore {
    /// Creates a bounded pool and validates connectivity with an initial `SELECT 1` probe.
    pub async fn connect(config: PgPoolConfig) -> BackendResult<Self> {
        let store = Self::new_lazy(config);
        if !store.health_probe().await {
            return Err(BackendError::DatabaseUnavailable(
                "initial PostgreSQL health probe failed".into(),
            ));
        }
        Ok(store)
    }

    /// Creates a bounded pool without opening connections until first acquisition or probe.
    pub fn new_lazy(config: PgPoolConfig) -> Self {
        let max_size = config.max_size.clamp(1, 32);
        Self {
            permits: Arc::new(Semaphore::new(max_size)),
            idle: Arc::new(Mutex::new(Vec::with_capacity(max_size))),
            in_use: Arc::new(AtomicUsize::new(0)),
            db_available: Arc::new(AtomicBool::new(true)),
            wait_latencies: Arc::new(Mutex::new(LatencyWindow::default())),
            config: Arc::new(config),
        }
    }

    pub fn world_id(&self) -> WorldId {
        self.config.world_id
    }

    pub fn is_available(&self) -> bool {
        self.db_available.load(Ordering::Acquire)
    }

    pub fn set_available(&self, available: bool) {
        self.db_available.store(available, Ordering::Release);
    }

    /// Live `SELECT 1` health probe updating `db_available` (`BE012-I05`, `BE24` §3.1).
    pub async fn health_probe(&self) -> bool {
        let ok = match timeout(PROBE_TIMEOUT, self.acquire_inner(false)).await {
            Ok(Ok(conn)) => {
                matches!(
                    timeout(PROBE_TIMEOUT, conn.client().simple_query("SELECT 1")).await,
                    Ok(Ok(_))
                )
            }
            _ => false,
        };
        self.db_available.store(ok, Ordering::Release);
        ok
    }

    /// Acquires a pooled connection, failing closed immediately when `db_available == false`.
    pub async fn acquire(&self) -> BackendResult<PooledConn> {
        if !self.is_available() {
            return Err(BackendError::DatabaseUnavailable(
                "authoritative PostgreSQL marked unavailable; failing closed".into(),
            ));
        }
        self.acquire_inner(true).await
    }

    async fn acquire_inner(&self, mark_down_on_err: bool) -> BackendResult<PooledConn> {
        let started = Instant::now();
        let permit = timeout(
            self.config.acquire_timeout,
            self.permits.clone().acquire_owned(),
        )
        .await
        .map_err(|_| BackendError::DatabaseUnavailable("SQL pool acquire timeout".into()))?
        .map_err(|_| BackendError::DatabaseUnavailable("SQL pool closed".into()))?;

        let wait_us = started.elapsed().as_micros() as u64;
        self.wait_latencies.lock().await.record_us(wait_us);

        let existing = {
            let mut idle = self.idle.lock().await;
            let mut chosen = None;
            while let Some(c) = idle.pop() {
                if !c.is_closed() {
                    chosen = Some(c);
                    break;
                }
            }
            chosen
        };

        let client = match existing {
            Some(c) => c,
            None => match open_client(&self.config.dsn, self.config.connect_timeout).await {
                Ok(c) => c,
                Err(err) => {
                    if mark_down_on_err {
                        self.db_available.store(false, Ordering::Release);
                    }
                    return Err(err);
                }
            },
        };
        self.in_use.fetch_add(1, Ordering::Relaxed);
        Ok(PooledConn {
            client: Some(client),
            idle: Arc::clone(&self.idle),
            in_use: Arc::clone(&self.in_use),
            _permit: permit,
        })
    }

    /// Returns live pool gauges and p99 wait time (`BE24` §4.4).
    pub async fn pool_metrics(&self) -> PgPoolMetrics {
        let wait_us_p99 = self.wait_latencies.lock().await.percentile(99);
        PgPoolMetrics {
            in_use: self.in_use.load(Ordering::Relaxed),
            max_size: self.config.max_size,
            wait_us_p99,
            available: self.is_available(),
        }
    }
}

/// Opens a fresh `tokio_postgres::Client` bounded by `connect_timeout`.
pub async fn open_client(dsn: &str, connect_timeout: Duration) -> BackendResult<Client> {
    let (client, connection) = timeout(connect_timeout, tokio_postgres::connect(dsn, NoTls))
        .await
        .map_err(|_| BackendError::DatabaseUnavailable("PostgreSQL connect timeout".into()))?
        .map_err(|e| BackendError::DatabaseUnavailable(format!("PostgreSQL connect error: {e}")))?;
    tokio::spawn(async move {
        if let Err(err) = connection.await {
            tracing::warn!(error = %err, "PostgreSQL connection background driver exited");
        }
    });
    Ok(client)
}

/// Begins a `ReadCommitted` transaction with mandatory `BE24` §3.1 safety timeouts and `search_path`.
pub async fn begin_guarded_tx(client: &mut Client) -> BackendResult<Transaction<'_>> {
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .map_err(|e| map_pg_err("begin transaction", e))?;
    tx.batch_execute(
        "SET LOCAL lock_timeout = '1s';
         SET LOCAL statement_timeout = '5s';
         SET LOCAL search_path = pg_catalog;",
    )
    .await
    .map_err(|e| map_pg_err("set transaction safety settings", e))?;
    Ok(tx)
}

/// Maps `tokio_postgres::Error` into structured domain errors without exposing secrets.
pub fn map_pg_err(context: &'static str, err: tokio_postgres::Error) -> BackendError {
    if let Some(db) = err.as_db_error() {
        let code = db.code();
        if *code == SqlState::UNIQUE_VIOLATION {
            return BackendError::AlreadyExists(format!("{context}: duplicate key"));
        }
        if *code == SqlState::CHECK_VIOLATION || *code == SqlState::FOREIGN_KEY_VIOLATION {
            return BackendError::InvalidState(format!("{context}: constraint rejected"));
        }
        if *code == SqlState::INSUFFICIENT_PRIVILEGE {
            return BackendError::PermissionDenied(format!("{context}: insufficient privilege"));
        }
        if *code == SqlState::LOCK_NOT_AVAILABLE || *code == SqlState::T_R_DEADLOCK_DETECTED {
            return BackendError::DatabaseUnavailable(format!("{context}: lock contention"));
        }
    }
    BackendError::DatabaseUnavailable(format!("{context}: {err}"))
}

pub(crate) fn i64_id(val: u64, label: &'static str) -> BackendResult<i64> {
    i64::try_from(val).map_err(|_| BackendError::InvalidInput(format!("{label} exceeds bigint")))
}

pub(crate) fn u64_id(val: i64, label: &'static str) -> BackendResult<u64> {
    u64::try_from(val).map_err(|_| BackendError::InvalidState(format!("{label} is negative")))
}
