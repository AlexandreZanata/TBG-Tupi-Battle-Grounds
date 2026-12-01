//! Wired runtime transport: UDS framing, control messages, loopback bind guard, and live tick/pool metrics (`BE020`, `BE25` F5).

pub mod dispatcher;
pub mod gateway;
pub mod rolling_controller;
pub mod worker;

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UnixListener, UnixStream};
use tokio::sync::Mutex;

use crate::error::{BackendError, BackendResult};
use crate::gateway::UdsWorkerFrame;
use crate::ids::{AccountId, CharacterId, OwnerGeneration, SessionGeneration, TimestampMs};
use crate::observability::LatencyWindow;
use crate::pg_store::PgPoolMetrics;
use crate::protocol::DomainReply;
use crate::rolling_deploy::WorkerSlot;
use crate::snapshots::SealedRegionSnapshot;

/// Hard ceiling for UDS request/reply messages (covers sealed region snapshots + domain envelopes).
pub const MAX_UDS_PACKET_BYTES: usize = 2 * 1024 * 1024;

/// Returns current wall-clock Unix time in milliseconds.
pub fn now_unix_ms() -> TimestampMs {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Hard loopback bind enforcement with zero CLI/env override (`BE24` §5.1, `SECURITY.md`).
pub async fn bind_loopback_tcp(addr: SocketAddr) -> BackendResult<TcpListener> {
    if !addr.ip().is_loopback() {
        return Err(BackendError::InvalidInput(format!(
            "refusing non-loopback admin/metrics listener {addr}; only 127.0.0.1 or ::1 is permitted"
        )));
    }
    TcpListener::bind(addr)
        .await
        .map_err(|e| BackendError::InvalidState(format!("bind loopback {addr}: {e}")))
}

/// Binds a local Unix Domain Socket after unlinking ONLY a stale socket at `path` and sets mode `0660`.
pub fn bind_restricted_uds(path: &Path) -> BackendResult<UnixListener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| BackendError::InvalidState(format!("create uds dir: {e}")))?;
    }
    if path.exists() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            let meta = std::fs::symlink_metadata(path)
                .map_err(|e| BackendError::InvalidState(format!("stat existing uds: {e}")))?;
            if !meta.file_type().is_socket() {
                return Err(BackendError::InvalidInput(format!(
                    "refusing to unlink non-socket path {}",
                    path.display()
                )));
            }
        }
        std::fs::remove_file(path)
            .map_err(|e| BackendError::InvalidState(format!("unlink stale uds: {e}")))?;
    }
    let listener = UnixListener::bind(path)
        .map_err(|e| BackendError::InvalidState(format!("bind uds {}: {e}", path.display())))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o660))
            .map_err(|e| BackendError::InvalidState(format!("chmod 0660 uds: {e}")))?;
    }
    Ok(listener)
}

/// Request packet multiplexed over a Worker's local UDS socket (`worker-{a,b}.sock`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerUdsRequest {
    Domain {
        frame: UdsWorkerFrame,
        access_token: Option<String>,
        active_character_id: Option<CharacterId>,
        client_ip: String,
    },
    Control(WorkerControlCmd),
}

/// Reply packet returned by a Worker over its UDS socket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerUdsReply {
    Domain(WorkerDomainReply),
    Control(ControlAck),
}

/// Domain reply tagged with worker slot, fencing generation, and session state updates for Gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerDomainReply {
    pub region_id: String,
    pub worker_slot: WorkerSlot,
    pub owner_generation: OwnerGeneration,
    pub reply: DomainReply,
    pub bound_account_id: Option<AccountId>,
    pub bound_session_generation: Option<SessionGeneration>,
    pub bound_access_token: Option<String>,
    pub bound_character_id: Option<CharacterId>,
    pub bound_region_id: Option<String>,
    pub supersede_disconnect: bool,
}

/// Control commands sent by the rolling-deploy controller or admin CLI to a Worker over UDS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerControlCmd {
    DrainAndExport {
        region_id: String,
        expected_generation: OwnerGeneration,
    },
    StageSnapshot {
        sealed: SealedRegionSnapshot,
    },
    ActivateRegion {
        region_id: String,
        owner_generation: OwnerGeneration,
    },
    DropRegion {
        region_id: String,
    },
    ReloadContent {
        content_dir: String,
        assets_path: Option<String>,
    },
    RollbackContent {
        target_revision: u32,
    },
}

/// Control commands sent to Gateway over `/run/tbg-origins/gateway-control.sock`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GatewayControlCmd {
    UpdateRoute {
        region_id: String,
        slot: WorkerSlot,
        owner_generation: OwnerGeneration,
        handoff_buffering: bool,
    },
    GetRoute {
        region_id: String,
    },
}

/// Structured reply to a Worker or Gateway control command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlAck {
    pub ok: bool,
    pub message: String,
    pub snapshot: Option<SealedRegionSnapshot>,
    pub owner_generation: Option<OwnerGeneration>,
    pub slot: Option<WorkerSlot>,
}

impl ControlAck {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
            snapshot: None,
            owner_generation: None,
            slot: None,
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
            snapshot: None,
            owner_generation: None,
            slot: None,
        }
    }
}

/// Writes one length-prefixed Postcard packet to a `UnixStream`.
pub async fn write_uds_packet<T: Serialize>(
    stream: &mut UnixStream,
    value: &T,
) -> BackendResult<()> {
    let body = postcard::to_allocvec(value)
        .map_err(|e| BackendError::Protocol(format!("encode uds packet: {e}")))?;
    if body.len() > MAX_UDS_PACKET_BYTES {
        return Err(BackendError::Protocol("uds packet exceeds ceiling".into()));
    }
    let header = (body.len() as u32).to_be_bytes();
    stream
        .write_all(&header)
        .await
        .map_err(|e| BackendError::DatabaseUnavailable(format!("uds write header: {e}")))?;
    stream
        .write_all(&body)
        .await
        .map_err(|e| BackendError::DatabaseUnavailable(format!("uds write body: {e}")))?;
    stream
        .flush()
        .await
        .map_err(|e| BackendError::DatabaseUnavailable(format!("uds flush: {e}")))?;
    Ok(())
}

/// Reads one length-prefixed Postcard packet from a `UnixStream`.
pub async fn read_uds_packet<T: for<'de> Deserialize<'de>>(
    stream: &mut UnixStream,
) -> BackendResult<T> {
    let mut header = [0u8; 4];
    stream
        .read_exact(&mut header)
        .await
        .map_err(|e| BackendError::DatabaseUnavailable(format!("uds read header: {e}")))?;
    let len = u32::from_be_bytes(header) as usize;
    if len == 0 || len > MAX_UDS_PACKET_BYTES {
        return Err(BackendError::Protocol(format!(
            "invalid uds packet length {len}"
        )));
    }
    let mut buf = vec![0u8; len];
    stream
        .read_exact(&mut buf)
        .await
        .map_err(|e| BackendError::DatabaseUnavailable(format!("uds read body: {e}")))?;
    let (decoded, rest): (T, &[u8]) = postcard::take_from_bytes(&buf)
        .map_err(|e| BackendError::Protocol(format!("decode uds packet: {e}")))?;
    if !rest.is_empty() {
        return Err(BackendError::Protocol(
            "trailing bytes in uds packet".into(),
        ));
    }
    Ok(decoded)
}

/// Sends a single request/reply RPC over a local UDS socket.
pub async fn uds_rpc<Req: Serialize, Resp: for<'de> Deserialize<'de>>(
    path: &Path,
    req: &Req,
) -> BackendResult<Resp> {
    let mut stream = UnixStream::connect(path).await.map_err(|e| {
        BackendError::DatabaseUnavailable(format!("connect uds {}: {e}", path.display()))
    })?;
    write_uds_packet(&mut stream, req).await?;
    read_uds_packet(&mut stream).await
}

/// Live worker runtime metrics (20 Hz simulation tick timings, SQL pool, Argon2 queue, `BE24` §4.4).
#[derive(Default)]
pub struct WorkerRuntimeMetrics {
    pub ticks_total: AtomicU64,
    pub delayed_ticks_total: AtomicU64,
    pub argon2_active_jobs: AtomicUsize,
    pub shutting_down: AtomicBool,
    tick_latencies: Mutex<LatencyWindow>,
    argon2_wait_latencies: Mutex<LatencyWindow>,
}

impl WorkerRuntimeMetrics {
    pub async fn record_tick(&self, duration_us: u64, delayed: bool) {
        self.ticks_total.fetch_add(1, Ordering::Relaxed);
        if delayed {
            self.delayed_ticks_total.fetch_add(1, Ordering::Relaxed);
        }
        self.tick_latencies.lock().await.record_us(duration_us);
    }

    pub async fn record_argon2_wait(&self, wait_us: u64) {
        self.argon2_wait_latencies.lock().await.record_us(wait_us);
    }

    pub async fn render_prometheus_appendix(&self, pool: PgPoolMetrics) -> String {
        let tick_w = self.tick_latencies.lock().await;
        let tick_p95 = tick_w.p95();
        let tick_p99 = tick_w.p99();
        drop(tick_w);
        let argon2_p99 = self.argon2_wait_latencies.lock().await.p99();

        let mut out = String::with_capacity(512);
        let _ = writeln!(out, "# TYPE tbg_ticks_total counter");
        let _ = writeln!(
            out,
            "tbg_ticks_total {}",
            self.ticks_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE tbg_delayed_ticks_total counter");
        let _ = writeln!(
            out,
            "tbg_delayed_ticks_total {}",
            self.delayed_ticks_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE tbg_tick_duration_us_p95 gauge");
        let _ = writeln!(out, "tbg_tick_duration_us_p95 {tick_p95}");
        let _ = writeln!(out, "# TYPE tbg_tick_duration_us_p99 gauge");
        let _ = writeln!(out, "tbg_tick_duration_us_p99 {tick_p99}");
        let _ = writeln!(out, "# TYPE tbg_db_pool_in_use gauge");
        let _ = writeln!(out, "tbg_db_pool_in_use {}", pool.in_use);
        let _ = writeln!(out, "# TYPE tbg_db_pool_wait_us_p99 gauge");
        let _ = writeln!(out, "tbg_db_pool_wait_us_p99 {}", pool.wait_us_p99);
        let _ = writeln!(out, "# TYPE tbg_argon2_active_jobs gauge");
        let _ = writeln!(
            out,
            "tbg_argon2_active_jobs {}",
            self.argon2_active_jobs.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE tbg_argon2_queue_wait_us_p99 gauge");
        let _ = writeln!(out, "tbg_argon2_queue_wait_us_p99 {argon2_p99}");
        out
    }
}
