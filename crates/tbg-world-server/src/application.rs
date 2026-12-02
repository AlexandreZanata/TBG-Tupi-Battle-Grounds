//! Compose the local server and coordinate listener and world shutdown.

use std::{fmt, future::Future, net::SocketAddr, time::Duration};

use tbg_world_core::{
    RegionActivation, RegionId, RegionRunId, WorldId, WorldState, content::Catalog,
};
use tokio::{
    net::TcpListener,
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
    pub unconfirmed_transfers: Option<usize>,
    pub unconfirmed_rewards: Option<usize>,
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
    let mut world = activate_world(&catalog)?;
    let mut restored = None;
    let database = Database::open_authority(database, &catalog)
        .await
        .map_err(|_| ServerError::Database)?;
    let authority = AuthoritySignals {
        closed: database.authority_closed().ok_or(ServerError::Database)?,
        lost: database.authority_lost().ok_or(ServerError::Database)?,
    };
    let (gameplay, gameplay_addr) = bind(config.gameplay).await?;
    let (operations, operations_addr) = bind(config.operations).await?;
    #[cfg(unix)]
    let edge = if let Some(hot) = &config.hot {
        let gateway = crate::transport::hot_edge::Endpoint::bind(&hot.socket)
            .await
            .map_err(|_| ServerError::Bind)?;
        if hot.restore {
            let (meta, image) =
                crate::runtime::cutover::read(&hot.image).ok_or(ServerError::World)?;
            world
                .restore_checkpoint_image(&image)
                .map_err(|_| ServerError::World)?;
            restored = Some(meta);
        } else if hot.image.try_exists().map_err(|_| ServerError::World)? {
            return Err(ServerError::World);
        }
        Some(gateway)
    } else {
        None
    };
    let (world, owner) = WorldHandle::spawn_prepared(
        world,
        catalog,
        database.clone(),
        config.hot.map(|hot| hot.image),
        restored,
    )
    .ok_or(ServerError::World)?;
    let transport = Transport::new(
        config.admission,
        config.browser_origin,
        world.clone(),
        database.clone(),
    );
    #[cfg(unix)]
    let edge_enabled = edge.is_some();
    #[cfg(not(unix))]
    let edge_enabled = false;
    let public = if edge_enabled {
        transport::account_router(transport.clone())
    } else {
        transport::router(transport.clone())
    };
    let private = operations::router(world.clone(), transport.clone(), database);
    let (request_stop, requested) = oneshot::channel();
    let (http_stop, game_stop) = watch::channel(false);
    let ops_stop = http_stop.subscribe();
    let mut http = JoinSet::new();
    #[cfg(unix)]
    if let Some(edge) = edge {
        let private = transport.clone();
        let stop = http_stop.subscribe();
        http.spawn(async move { edge.run(private, stop).await });
    }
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
                unconfirmed_transfers = ?report.map(|report| report.unconfirmed_transfers),
                unconfirmed_rewards = ?report.map(|report| report.unconfirmed_rewards),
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
        unconfirmed_transfers: report.map(|report| report.unconfirmed_transfers),
        unconfirmed_rewards: report.map(|report| report.unconfirmed_rewards),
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

async fn bind(addr: SocketAddr) -> Result<(TcpListener, SocketAddr), ServerError> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|_| ServerError::Bind)?;
    let addr = listener.local_addr().map_err(|_| ServerError::Bind)?;
    Ok((listener, addr))
}

fn activate_world(catalog: &Catalog) -> Result<WorldState, ServerError> {
    let mut seed = [0; 8];
    getrandom::fill(&mut seed).map_err(|_| ServerError::World)?;
    let ordered = catalog.ordered_regions();
    let mut activations = Vec::with_capacity(ordered.len());
    for (index, region) in ordered.iter().enumerate() {
        let region_id = RegionId::new((index + 1) as u64).ok_or(ServerError::World)?;
        activations.push(RegionActivation {
            region: region_id,
            catalog_key: region.key(),
            run: new_run()?,
        });
    }
    WorldState::with_regions(
        WorldId::FIRST,
        catalog,
        &activations,
        u64::from_le_bytes(seed),
    )
    .map_err(|_| ServerError::World)
}

fn new_run() -> Result<RegionRunId, ServerError> {
    let mut raw = [0; 16];
    getrandom::fill(&mut raw).map_err(|_| ServerError::World)?;
    RegionRunId::new(u128::from_le_bytes(raw)).ok_or(ServerError::World)
}
