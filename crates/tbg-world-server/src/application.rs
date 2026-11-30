//! Compose the local server and coordinate listener and world shutdown.

use std::{fmt, future::Future, io, net::SocketAddr, time::Duration};

use axum::serve::ListenerExt;
use tbg_world_core::{
    RegionActivation, RegionId, RegionRunId, WorldId, WorldState, content::Catalog,
};
use tokio::{
    net::{TcpListener, TcpSocket},
    sync::{oneshot, watch},
    task::{JoinHandle, JoinSet},
    time::timeout,
};

use crate::{
    ServerConfig, operations,
    persistence::{Database, DatabaseConfig},
    runtime::{DrainReport, WorldHandle},
    transport::{self, Transport},
};

const OWNER_STOP_LIMIT: Duration = Duration::from_secs(12);
const HTTP_STOP_LIMIT: Duration = Duration::from_secs(2);
// Matches the backlog Tokio uses for a plainly bound listener.
const LISTEN_BACKLOG: u32 = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServerError {
    Catalog,
    Database,
    Bind,
    World,
    AuthorityLost,
    Stopped,
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Catalog => "gameplay catalog is unavailable or invalid",
            Self::Database => "Origins database is unavailable or incompatible",
            Self::Bind => "local Origins listener could not be bound",
            Self::World => "authoritative regions could not be initialized",
            Self::AuthorityLost => "Origins database authority was lost",
            Self::Stopped => "Origins service stopped unexpectedly",
        })
    }
}

impl std::error::Error for ServerError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShutdownReport {
    pub clean: bool,
    pub unconfirmed_checkpoints: Option<usize>,
}

pub struct RunningServer {
    pub gameplay_addr: SocketAddr,
    pub operations_addr: SocketAddr,
    request_stop: oneshot::Sender<()>,
    task: JoinHandle<Result<ShutdownReport, ServerError>>,
}

impl RunningServer {
    pub async fn run_until(
        mut self,
        shutdown: impl Future<Output = ()>,
    ) -> Result<ShutdownReport, ServerError> {
        tokio::select! {
            result = &mut self.task => result.map_err(|_| ServerError::Stopped)?,
            _ = shutdown => {
                let _ = self.request_stop.send(());
                self.task.await.map_err(|_| ServerError::Stopped)?
            }
        }
    }

    pub async fn shutdown(self) -> Result<ShutdownReport, ServerError> {
        self.run_until(std::future::ready(())).await
    }
}

pub async fn start(
    config: ServerConfig,
    database: &DatabaseConfig,
    catalog: Catalog,
) -> Result<RunningServer, ServerError> {
    let world = activate_world(&catalog)?;
    let database = Database::open_authority(database, &catalog)
        .await
        .map_err(|_| ServerError::Database)?;
    let authority = AuthoritySignals {
        closed: database.authority_closed().ok_or(ServerError::Database)?,
        lost: database.authority_lost().ok_or(ServerError::Database)?,
    };
    let (gameplay, gameplay_addr) = bind(config.gameplay, config.gameplay_send_buffer).await?;
    let (operations, operations_addr) = bind(config.operations, None).await?;
    let (world, owner) = WorldHandle::spawn(world, catalog, database.clone());
    let transport = Transport::new(
        config.dev_enabled,
        config.browser_origin,
        world.clone(),
        database.clone(),
    );
    let public = transport::router(transport.clone());
    let private = operations::router(world.clone(), transport.clone(), database);
    let (request_stop, requested) = oneshot::channel();
    let (http_stop, game_stop) = watch::channel(false);
    let ops_stop = http_stop.subscribe();
    let mut http = JoinSet::new();
    // The single writer already paces and coalesces whole envelopes, so Nagle
    // would only hold a small control behind an unacknowledged view (C008).
    let gameplay = gameplay.tap_io(|stream| {
        let _ = stream.set_nodelay(true);
    });
    http.spawn(async move {
        axum::serve(
            gameplay,
            public.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(listener_shutdown(game_stop))
        .await
    });
    http.spawn(async move {
        axum::serve(operations, private)
            .with_graceful_shutdown(listener_shutdown(ops_stop))
            .await
    });
    let task = tokio::spawn(supervise(
        world, transport, owner, http, http_stop, requested, authority,
    ));
    Ok(RunningServer {
        gameplay_addr,
        operations_addr,
        request_stop,
        task,
    })
}

async fn supervise(
    world: WorldHandle,
    transport: Transport,
    mut owner: JoinHandle<DrainReport>,
    mut http: JoinSet<std::io::Result<()>>,
    http_stop: watch::Sender<bool>,
    requested: oneshot::Receiver<()>,
    mut authority: AuthoritySignals,
) -> Result<ShutdownReport, ServerError> {
    let exit = tokio::select! {
        _ = requested => Exit::Requested,
        _ = listener_shutdown(authority.lost) => Exit::Authority,
        _ = http.join_next() => Exit::Listener,
        report = &mut owner => Exit::Owner(report.ok()),
    };
    world.begin_shutdown();
    transport.begin_shutdown();
    drop(transport);
    http_stop.send_replace(true);
    let report = match exit {
        Exit::Owner(report) => report,
        _ => finish_owner(&mut owner).await,
    };
    let listeners_stopped = timeout(HTTP_STOP_LIMIT, async {
        while let Some(result) = http.join_next().await {
            if !matches!(result, Ok(Ok(()))) {
                return false;
            }
        }
        true
    })
    .await
    .unwrap_or(false);
    let database_stopped = timeout(HTTP_STOP_LIMIT, async {
        authority.closed.wait_for(|closed| *closed).await.is_ok()
    })
    .await
    .unwrap_or(false);
    match exit {
        Exit::Authority => {
            tracing::warn!(
                unconfirmed_checkpoints = ?report.map(|report| report.unconfirmed_checkpoints),
                "Origins authority connection lost during service"
            );
            return Err(ServerError::AuthorityLost);
        }
        Exit::Listener | Exit::Owner(_) => return Err(ServerError::Stopped),
        Exit::Requested => {}
    }
    Ok(ShutdownReport {
        clean: listeners_stopped && database_stopped && report.is_some_and(|report| report.clean),
        unconfirmed_checkpoints: report.map(|report| report.unconfirmed_checkpoints),
    })
}

enum Exit {
    Requested,
    Authority,
    Listener,
    Owner(Option<DrainReport>),
}

struct AuthoritySignals {
    closed: watch::Receiver<bool>,
    lost: watch::Receiver<bool>,
}

async fn finish_owner(owner: &mut JoinHandle<DrainReport>) -> Option<DrainReport> {
    match timeout(OWNER_STOP_LIMIT, &mut *owner).await {
        Ok(report) => report.ok(),
        Err(_) => {
            owner.abort();
            None
        }
    }
}

async fn listener_shutdown(mut stop: watch::Receiver<bool>) {
    let _ = stop.wait_for(|stopping| *stopping).await;
}

async fn bind(
    addr: SocketAddr,
    send_buffer: Option<u32>,
) -> Result<(TcpListener, SocketAddr), ServerError> {
    let listener = match send_buffer {
        None => TcpListener::bind(addr).await,
        Some(bytes) => bind_with_send_buffer(addr, bytes),
    }
    .map_err(|_| ServerError::Bind)?;
    let addr = listener.local_addr().map_err(|_| ServerError::Bind)?;
    Ok((listener, addr))
}

/// Accepted sockets inherit the listener's send buffer. An explicit size also
/// stops kernel autotuning from growing the queue of frames that a newer view
/// can no longer replace (C008-I02).
fn bind_with_send_buffer(addr: SocketAddr, bytes: u32) -> io::Result<TcpListener> {
    let socket = if addr.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    // Keep the address reuse that a plainly bound Tokio listener has on Unix.
    #[cfg(not(windows))]
    socket.set_reuseaddr(true)?;
    socket.set_send_buffer_size(bytes)?;
    socket.bind(addr)?;
    socket.listen(LISTEN_BACKLOG)
}

fn activate_world(catalog: &Catalog) -> Result<WorldState, ServerError> {
    let forest = RegionId::new(2).ok_or(ServerError::World)?;
    let mut seed = [0; 8];
    getrandom::fill(&mut seed).map_err(|_| ServerError::World)?;
    WorldState::new(
        WorldId::FIRST,
        catalog,
        [
            RegionActivation {
                region: RegionId::FIRST,
                catalog_key: "capital",
                run: new_run()?,
            },
            RegionActivation {
                region: forest,
                catalog_key: "outer-forest",
                run: new_run()?,
            },
        ],
        u64::from_le_bytes(seed),
    )
    .map_err(|_| ServerError::World)
}

fn new_run() -> Result<RegionRunId, ServerError> {
    let mut raw = [0; 16];
    getrandom::fill(&mut raw).map_err(|_| ServerError::World)?;
    RegionRunId::new(u128::from_le_bytes(raw)).ok_or(ServerError::World)
}
