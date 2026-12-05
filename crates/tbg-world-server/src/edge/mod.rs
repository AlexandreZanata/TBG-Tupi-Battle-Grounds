//! Keep public WebSockets alive while the single PostgreSQL authority changes process.

mod accounts;
mod control;
mod session;

use crate::{
    Admission,
    transport::{
        admitted_client,
        limits::{
            ACTIVE_CONNECTIONS, AttemptTable, HANDSHAKE_TIMEOUT, MAX_WRITE_BUFFER,
            PENDING_HANDSHAKES, READ_BUFFER,
        },
        origin_allowed,
    },
};
use axum::{
    Router,
    extract::{ConnectInfo, State, WebSocketUpgrade},
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use std::{
    io,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tbg_world_protocol::MAX_CLIENT_FRAME;
use tokio::{
    net::TcpListener,
    sync::{RwLock, Semaphore, watch},
    time::{Instant, timeout},
};

const BARRIER: Duration = Duration::from_secs(12);
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Serving,
    Holding,
    Sealed,
    Restoring,
    Activating,
    Reattaching,
}
#[derive(Clone)]
struct Route {
    active: usize,
    origin: usize,
    generation: u64,
    phase: Phase,
    attached: Arc<AtomicUsize>,
    attach_failed: Arc<AtomicBool>,
}
struct Slot {
    socket: PathBuf,
    accounts: SocketAddr,
    health: SocketAddr,
}
struct Edge {
    slots: [Slot; 2],
    route: watch::Sender<Route>,
    admission: RwLock<()>,
    admin: tokio::sync::Mutex<()>,
    attempts: Mutex<AttemptTable<IpAddr>>,
    pending: Arc<Semaphore>,
    online: Arc<Semaphore>,
    account_slots: Arc<Semaphore>,
    frozen: AtomicUsize,
    peers: AtomicUsize,
    browser_origin: Option<String>,
}
type Shared = Arc<Edge>;

fn bad(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn setting(key: &str) -> io::Result<String> {
    std::env::var(key).map_err(|_| bad("missing required edge setting"))
}
fn local(key: &str) -> io::Result<SocketAddr> {
    setting(key)?
        .parse::<SocketAddr>()
        .ok()
        .filter(|a| a.ip().is_loopback() && a.port() != 0)
        .ok_or(bad("edge listeners must use explicit loopback addresses"))
}
fn slot(key: &str) -> io::Result<Slot> {
    Ok(Slot {
        socket: setting(&format!("TBG_EDGE_{key}_SOCKET"))?.into(),
        accounts: local(&format!("TBG_EDGE_{key}_ACCOUNTS"))?,
        health: local(&format!("TBG_EDGE_{key}_HEALTH"))?,
    })
}
fn route_name(slot: usize) -> &'static str {
    if slot == 0 { "a" } else { "b" }
}

pub async fn run() -> io::Result<()> {
    let game = local("TBG_EDGE_BIND")?;
    let admin_path = PathBuf::from(setting("TBG_EDGE_ADMIN_SOCKET")?);
    let slots = [slot("A")?, slot("B")?];
    if slots[0].socket == slots[1].socket
        || slots.iter().any(|s| s.accounts == game || s.health == game)
    {
        return Err(bad("edge slots must be distinct from the public listener"));
    }
    for path in [&admin_path, &slots[0].socket, &slots[1].socket] {
        private_parent(path)?;
    }
    let state_path = std::env::var_os("TBG_EDGE_STATE_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| admin_path.with_extension("active"));
    private_parent(&state_path)?;
    let ops = local("TBG_EDGE_OPS_BIND")?;
    let active = match std::fs::read_to_string(&state_path) {
        Ok(value) => match value.trim() {
            "a" => 0,
            "b" => 1,
            _ => return Err(bad("invalid active slot record")),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
        Err(e) => return Err(e),
    };
    let (route, _) = watch::channel(Route {
        active,
        origin: active,
        generation: 0,
        phase: Phase::Serving,
        attached: Arc::new(AtomicUsize::new(0)),
        attach_failed: Arc::new(AtomicBool::new(false)),
    });
    let edge = Arc::new(Edge {
        slots,
        route,
        admission: RwLock::new(()),
        admin: tokio::sync::Mutex::new(()),
        attempts: Mutex::new(AttemptTable::default()),
        pending: Arc::new(Semaphore::new(PENDING_HANDSHAKES)),
        online: Arc::new(Semaphore::new(ACTIVE_CONNECTIONS)),
        account_slots: Arc::new(Semaphore::new(64)),
        frozen: AtomicUsize::new(0),
        peers: AtomicUsize::new(0),
        browser_origin: std::env::var("TBG_ORIGINS_BROWSER_ORIGIN").ok(),
    });
    let admin = control::bind(&admin_path)?;
    let listener = TcpListener::bind(game).await?;
    let app = Router::new()
        .route("/ws", get(upgrade))
        .route("/account", any(accounts::proxy))
        .route("/account/", any(accounts::proxy))
        .route("/account/{*rest}", any(accounts::proxy))
        .with_state(Arc::clone(&edge));
    let operations = TcpListener::bind(ops).await?;
    let health = Router::new()
        .route("/health", get(accounts::inspect))
        .route("/metrics", get(accounts::inspect))
        .route("/health/live", get(|| async { "live" }))
        .with_state(Arc::clone(&edge));
    tokio::select! {
        result=control::serve(admin,edge,state_path)=>result,
        result=axum::serve(listener,app.into_make_service_with_connect_info::<SocketAddr>()).into_future()=>result,
        result=axum::serve(operations,health).into_future()=>result,
    }
}
fn private_parent(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let parent = path
        .parent()
        .filter(|_| path.is_absolute())
        .ok_or(bad("private socket needs an absolute path"))?;
    let meta = std::fs::symlink_metadata(parent)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o027 != 0 {
        return Err(bad(
            "socket directory must be private to its service and trusted read-only group",
        ));
    }
    Ok(())
}

async fn upgrade(
    State(edge): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: Uri,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let player_identities = uri.query() == Some(tbg_world_protocol::PLAYER_IDENTITY_QUERY);
    let ip = match admitted_client(Admission::Preview, peer.ip().to_canonical(), &headers) {
        Ok(ip) => ip,
        Err(status) => return status.into_response(),
    };
    if !origin_allowed(edge.browser_origin.as_deref(), &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !edge
        .attempts
        .lock()
        .is_ok_and(|mut table| table.acquire(ip, Instant::now()))
    {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Ok(pending) = Arc::clone(&edge.pending).try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    ws.max_frame_size(MAX_CLIENT_FRAME)
        .max_message_size(MAX_CLIENT_FRAME)
        .read_buffer_size(READ_BUFFER)
        .write_buffer_size(0)
        .max_write_buffer_size(MAX_WRITE_BUFFER)
        .accept_unmasked_frames(false)
        .on_upgrade(move |ws| session::run(edge, ws, ip, pending, player_identities))
}

impl Edge {
    async fn serving(&self) -> io::Result<(usize, tokio::sync::RwLockReadGuard<'_, ()>)> {
        let mut rx = self.route.subscribe();
        timeout(HANDSHAKE_TIMEOUT, async {
            loop {
                rx.wait_for(|r| r.phase == Phase::Serving)
                    .await
                    .map_err(|_| bad("edge stopped"))?;
                let guard = self.admission.read().await;
                let route = self.route.borrow().clone();
                if route.phase == Phase::Serving {
                    return Ok((route.active, guard));
                }
            }
        })
        .await
        .map_err(|_| bad("admission wait expired"))?
    }
}
struct Count<'a>(&'a AtomicUsize);
impl<'a> Count<'a> {
    fn new(counter: &'a AtomicUsize) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        Self(counter)
    }
}
impl Drop for Count<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}
