//! Serve bounded v1.0 binary WebSockets on the explicit local gameplay listener.

mod accounts;
mod active;
mod connection;
#[cfg(unix)]
pub(crate) mod hot_edge;
pub(crate) mod limits;
mod metrics;
mod socket;

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{Arc, Mutex, atomic::Ordering::Relaxed},
};

use axum::{
    Router,
    extract::{ConnectInfo, State, WebSocketUpgrade, ws::rejection::WebSocketUpgradeRejection},
    http::{
        HeaderMap, StatusCode, Uri,
        header::{HeaderName, ORIGIN},
    },
    response::{IntoResponse, Response},
    routing::get,
};
use tbg_world_protocol::MAX_CLIENT_FRAME;
use tokio::{
    sync::{Semaphore, watch},
    time::Instant,
};

use crate::{config::Admission, persistence::Database, runtime::WorldHandle};
use limits::{
    ACTIVE_CONNECTIONS, AttemptTable, HANDSHAKE_TIMEOUT, MAX_WRITE_BUFFER, PENDING_HANDSHAKES,
    READ_BUFFER,
};
use metrics::Counters;

pub use metrics::TransportMetrics;

#[derive(Clone)]
pub struct Transport {
    state: Arc<Ingress>,
}

/// The local TLS proxy reports the client address in this header (ADR-0023).
const FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");

struct Ingress {
    accounts: accounts::Accounts,
    admission: Admission,
    allowed_origin: Option<String>,
    world: WorldHandle,
    database: Database,
    shutdown: watch::Sender<bool>,
    pending: Arc<Semaphore>,
    active: Arc<Semaphore>,
    ip_attempts: Mutex<AttemptTable<IpAddr>>,
    token_attempts: Mutex<AttemptTable<[u8; 32]>>,
    metrics: Arc<Counters>,
}

impl Transport {
    pub fn new(
        admission: Admission,
        allowed_origin: Option<String>,
        world: WorldHandle,
        database: Database,
    ) -> Self {
        Self {
            state: Arc::new(Ingress {
                accounts: accounts::Accounts::new(admission),
                admission,
                allowed_origin,
                world,
                database,
                shutdown: watch::Sender::new(false),
                pending: Arc::new(Semaphore::new(PENDING_HANDSHAKES)),
                active: Arc::new(Semaphore::new(ACTIVE_CONNECTIONS)),
                ip_attempts: Mutex::default(),
                token_attempts: Mutex::default(),
                metrics: Arc::default(),
            }),
        }
    }

    /// Cancel pending authentication; the region owner drains established leases.
    pub fn begin_shutdown(&self) {
        self.state.shutdown.send_replace(true);
    }

    pub fn metrics(&self) -> TransportMetrics {
        self.state.metrics.snapshot(
            PENDING_HANDSHAKES - self.state.pending.available_permits(),
            ACTIVE_CONNECTIONS - self.state.active.available_permits(),
            connection::End::LABELS,
        )
    }
}

/// Serve this router with socket ConnectInfo to preserve the loopback trust boundary.
pub fn router(transport: Transport) -> Router {
    Router::new()
        .route("/ws", get(upgrade))
        .merge(accounts::routes())
        .with_state(transport)
}

/// The stable edge owns all gameplay sockets when the Unix authority listener is enabled.
pub(crate) fn account_router(transport: Transport) -> Router {
    accounts::routes().with_state(transport)
}

async fn upgrade(
    State(transport): State<Transport>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: Uri,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let state = &transport.state;
    let player_identities = uri.query() == Some(tbg_world_protocol::PLAYER_IDENTITY_QUERY);
    let peer = peer.ip().to_canonical();
    let client = match admitted_client(state.admission, peer, &headers) {
        Ok(client) => client,
        Err(status) => return state.reject(status),
    };
    if !origin_allowed(state.allowed_origin.as_deref(), &headers) {
        return state.reject(StatusCode::FORBIDDEN);
    }
    let Ok(ws) = ws else {
        return state.reject(StatusCode::BAD_REQUEST);
    };
    if *state.shutdown.borrow() || !state.world.health().accepting {
        state.metrics.queue_pressure.fetch_add(1, Relaxed);
        return state.reject(StatusCode::SERVICE_UNAVAILABLE);
    }
    let now = Instant::now();
    let allowed = state
        .ip_attempts
        .lock()
        .is_ok_and(|mut attempts| attempts.acquire(client, now));
    if !allowed {
        return state.rate_reject_upgrade();
    }
    let Ok(pending) = state.pending.clone().try_acquire_owned() else {
        return state.rate_reject_upgrade();
    };
    let metrics = Arc::clone(&state.metrics);
    // Hyper can hold the upgrade callback while HTTP finishes. It must not
    // prolong admission or database access after the gameplay router stops.
    let connection = Arc::downgrade(state);

    // Axum does not negotiate WebSocket compression. Keep masking mandatory
    // and cap both the RFC frame and the post-reassembly application message.
    ws.max_frame_size(MAX_CLIENT_FRAME)
        .max_message_size(MAX_CLIENT_FRAME)
        .read_buffer_size(READ_BUFFER)
        .write_buffer_size(0)
        .max_write_buffer_size(MAX_WRITE_BUFFER)
        .accept_unmasked_frames(false)
        .on_failed_upgrade(move |_| {
            metrics.rejected_handshakes.fetch_add(1, Relaxed);
        })
        .on_upgrade(move |socket| async move {
            if let Some(state) = connection.upgrade() {
                connection::run(
                    socket,
                    state,
                    pending,
                    now + HANDSHAKE_TIMEOUT,
                    player_identities,
                )
                .await;
            }
        })
}

/// The address that pays the handshake budget, or the status that refuses the request.
pub(crate) fn admitted_client(
    admission: Admission,
    peer: IpAddr,
    headers: &HeaderMap,
) -> Result<IpAddr, StatusCode> {
    if admission == Admission::Closed {
        return Err(StatusCode::NOT_FOUND);
    }
    if !peer.is_loopback() {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut forwarded = headers.get_all(FORWARDED_FOR).iter();
    let Some(value) = forwarded.next() else {
        return Ok(loopback_budget(peer));
    };
    if admission == Admission::Development {
        // Development access is never proxied to other machines.
        return Err(StatusCode::FORBIDDEN);
    }
    let client = value
        .to_str()
        .ok()
        .and_then(|text| text.trim().parse::<IpAddr>().ok())
        .filter(|_| forwarded.next().is_none())
        .ok_or(StatusCode::BAD_REQUEST)?;
    Ok(client.to_canonical())
}

/// All IPv4 loopback aliases share one budget, separate from `::1`.
fn loopback_budget(peer: IpAddr) -> IpAddr {
    if peer.is_ipv6() {
        IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    }
}

pub(crate) fn origin_allowed(allowed: Option<&str>, headers: &HeaderMap) -> bool {
    let mut origins = headers.get_all(ORIGIN).iter();
    let Some(value) = origins.next() else {
        return true;
    };
    origins.next().is_none()
        && allowed.is_some_and(|allowed| {
            !matches!(allowed, "" | "*" | "null") && value.as_bytes() == allowed.as_bytes()
        })
}

impl Ingress {
    fn reject(&self, status: StatusCode) -> Response {
        self.metrics.rejected_upgrades.fetch_add(1, Relaxed);
        status.into_response()
    }

    fn rate_reject_upgrade(&self) -> Response {
        self.metrics.rate_limited.fetch_add(1, Relaxed);
        self.reject(StatusCode::TOO_MANY_REQUESTS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c010_c023_preview_budgets_the_forwarded_client_and_development_is_never_proxied() {
        let loopback: IpAddr = "127.0.0.2".parse().unwrap();
        let remote: IpAddr = "203.0.113.9".parse().unwrap();
        let mut proxied = HeaderMap::new();
        proxied.insert(FORWARDED_FOR, "198.51.100.7".parse().unwrap());
        let direct = HeaderMap::new();

        assert_eq!(
            admitted_client(Admission::Closed, loopback, &direct),
            Err(StatusCode::NOT_FOUND)
        );
        for admission in [Admission::Development, Admission::Preview] {
            assert_eq!(
                admitted_client(admission, remote, &direct),
                Err(StatusCode::FORBIDDEN)
            );
            assert_eq!(
                admitted_client(admission, loopback, &direct),
                Ok(IpAddr::V4(Ipv4Addr::LOCALHOST))
            );
        }
        assert_eq!(
            admitted_client(Admission::Development, loopback, &proxied),
            Err(StatusCode::FORBIDDEN)
        );
        assert_eq!(
            admitted_client(Admission::Preview, loopback, &proxied),
            Ok("198.51.100.7".parse().unwrap())
        );
        let mut forged = proxied.clone();
        forged.append(FORWARDED_FOR, "192.0.2.1".parse().unwrap());
        assert_eq!(
            admitted_client(Admission::Preview, loopback, &forged),
            Err(StatusCode::BAD_REQUEST)
        );
        let mut listed = HeaderMap::new();
        listed.insert(FORWARDED_FOR, "192.0.2.1, 198.51.100.7".parse().unwrap());
        assert_eq!(
            admitted_client(Admission::Preview, loopback, &listed),
            Err(StatusCode::BAD_REQUEST)
        );
    }

    #[test]
    fn origin_needs_one_exact_non_opaque_value_or_native_omission() {
        // C010-I01 and C023-I03: a single matching exact origin is required
        // for browser peers and an Origin override is never used.
        let allowed = "http://127.0.0.1:8080";
        let mut headers = HeaderMap::new();
        assert!(origin_allowed(None, &headers));
        headers.insert(ORIGIN, allowed.parse().unwrap());
        assert!(origin_allowed(Some(allowed), &headers));
        assert!(!origin_allowed(None, &headers));
        assert!(!origin_allowed(Some("http://localhost:8080"), &headers));
        assert!(!origin_allowed(Some("http://127.0.0.1:8081"), &headers));
        headers.append(ORIGIN, allowed.parse().unwrap());
        assert!(!origin_allowed(Some(allowed), &headers));
        headers.insert(ORIGIN, "null".parse().unwrap());
        assert!(!origin_allowed(Some("null"), &headers));
    }
}
