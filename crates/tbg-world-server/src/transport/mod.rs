//! Serve bounded v1.0 binary WebSockets on the explicit local gameplay listener.

mod active;
mod connection;
mod limits;
mod metrics;

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, atomic::Ordering::Relaxed},
};

use axum::{
    Router,
    extract::{ConnectInfo, State, WebSocketUpgrade, ws::rejection::WebSocketUpgradeRejection},
    http::{HeaderMap, StatusCode, header::ORIGIN},
    response::{IntoResponse, Response},
    routing::get,
};
use tbg_world_protocol::MAX_CLIENT_FRAME;
use tokio::{
    sync::{Semaphore, watch},
    time::Instant,
};

use crate::{persistence::Database, runtime::WorldHandle};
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

struct Ingress {
    dev_enabled: bool,
    allowed_origin: Option<String>,
    world: WorldHandle,
    database: Database,
    shutdown: watch::Sender<bool>,
    pending: Arc<Semaphore>,
    active: Arc<Semaphore>,
    ip_attempts: Mutex<AttemptTable<bool>>,
    token_attempts: Mutex<AttemptTable<[u8; 32]>>,
    metrics: Arc<Counters>,
}

impl Transport {
    pub fn new(
        dev_enabled: bool,
        allowed_origin: Option<String>,
        world: WorldHandle,
        database: Database,
    ) -> Self {
        Self {
            state: Arc::new(Ingress {
                dev_enabled,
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
        .with_state(transport)
}

async fn upgrade(
    State(transport): State<Transport>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let state = &transport.state;
    let peer = peer.ip().to_canonical();
    if !state.dev_enabled {
        return state.reject(StatusCode::NOT_FOUND);
    }
    if !peer.is_loopback() || !origin_allowed(state.allowed_origin.as_deref(), &headers) {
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
    // Normalize all IPv4 loopback aliases to a single budget separate from ::1.
    let allowed = state
        .ip_attempts
        .lock()
        .is_ok_and(|mut attempts| attempts.acquire(peer.is_ipv6(), now));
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
                connection::run(socket, state, pending, now + HANDSHAKE_TIMEOUT).await;
            }
        })
}

fn origin_allowed(allowed: Option<&str>, headers: &HeaderMap) -> bool {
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
