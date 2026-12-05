//! Bound the WebSocket lifetime and keep lease attachment inside admission.

use std::{
    sync::{Arc, atomic::Ordering::Relaxed},
    time::Duration,
};

use axum::extract::ws::{CloseFrame, Message, WebSocket, close_code};
use tbg_world_protocol::{ProtocolErrorCode, ServerMsg, WireError, decode_hello, encode_server};
use tokio::{
    sync::OwnedSemaphorePermit,
    time::{Instant, timeout_at},
};

use crate::{
    persistence::{StorageError, credential_digest},
    runtime::{AdmitError, CloseReason, Session},
};

use super::{
    Ingress,
    active::Driver,
    limits::{Budget, WRITE_TIMEOUT},
    metrics::{Counters, END_REASONS},
};

struct Attached {
    credential: [u8; 32],
    session: Session,
    _active: OwnedSemaphorePermit,
}

impl Drop for Attached {
    fn drop(&mut self) {
        self.session.input.close();
    }
}

pub(super) async fn run(
    mut socket: WebSocket,
    state: Arc<Ingress>,
    pending: OwnedSemaphorePermit,
    deadline: Instant,
    player_identities: bool,
) {
    let metrics = Arc::clone(&state.metrics);
    let mut shutdown = state.shutdown.subscribe();
    let mut account_changes = state.accounts.revocations.subscribe();
    let opened = tokio::select! {
        biased;
        _ = shutdown.wait_for(|stopping| *stopping) => Err(End::ShuttingDown),
        outcome = timeout_at(deadline, authenticate(&mut socket, &state, player_identities)) => {
            outcome.unwrap_or(Err(End::HandshakeTimeout))
        }
    };
    drop(state);
    let admitted = match opened {
        Ok(attached) => bootstrap(&mut socket, &metrics, attached, deadline).await,
        Err(reason) => Err(reason),
    };
    drop(pending);
    let reason = match admitted {
        Ok(mut attached) => {
            metrics.admitted_connections.fetch_add(1, Relaxed);
            let mut driver = Driver::new(attached.session.begin.region_epoch, Instant::now());
            let mut public = super::socket::Socket::Public(&mut socket);
            let reason = tokio::select! {
                biased;
                _ = account_revoked(&mut account_changes, attached.credential) => End::Protocol(ProtocolErrorCode::AdmissionDenied),
                reason = driver.run(&mut public, &mut attached.session, &metrics) => reason,
            };
            // Stop admissions from this generation before attempting a final wire close.
            drop(attached);
            reason
        }
        Err(reason) => {
            metrics.rejected_handshakes.fetch_add(1, Relaxed);
            reason
        }
    };
    metrics.finished(reason);
    close(&mut socket, &metrics, reason).await;
}

pub(super) async fn account_revoked(
    changes: &mut tokio::sync::broadcast::Receiver<[u8; 32]>,
    key: [u8; 32],
) {
    loop {
        match changes.recv().await {
            Ok(revoked) if revoked != key => continue,
            Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                std::future::pending::<()>().await
            }
            _ => return,
        }
    }
}

async fn authenticate(
    socket: &mut WebSocket,
    state: &Ingress,
    player_identities: bool,
) -> Result<Attached, End> {
    let mut socket_control = Budget::inbound(Instant::now());
    let hello = loop {
        match socket.recv().await {
            Some(Ok(Message::Binary(bytes))) => {
                state.metrics.read(bytes.len());
                break decode_hello(&bytes, &state.world.catalog_digest()).map_err(End::wire)?;
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {
                if !socket_control.spend(1, Instant::now()) {
                    return Err(End::RateLimited);
                }
            }
            message => return Err(End::unexpected(message)),
        }
    };
    let key = credential_digest(&hello.dev_credential);
    let allowed = state
        .token_attempts
        .lock()
        .is_ok_and(|mut table| table.acquire(key, Instant::now()));
    if !allowed {
        return Err(End::RateLimited);
    }
    if !state.world.health().accepting {
        return Err(End::Pressure);
    }
    let authenticated = state
        .database
        .authenticate(&hello.dev_credential)
        .await
        .map_err(|error| match error {
            StorageError::RejectedCredential => End::Protocol(ProtocolErrorCode::AdmissionDenied),
            _ => End::Unavailable,
        })?;
    let active = state
        .active
        .clone()
        .try_acquire_owned()
        .map_err(|_| End::Pressure)?;
    let session = if player_identities {
        state
            .world
            .attach_with_peer(authenticated, None, true)
            .await
    } else {
        state.world.attach(authenticated).await
    }
    .map_err(|error| match error {
        AdmitError::Busy => End::Pressure,
        AdmitError::Unavailable | AdmitError::InvalidLocation => End::Unavailable,
    })?;
    Ok(Attached {
        credential: key,
        session,
        _active: active,
    })
}

async fn bootstrap(
    socket: &mut WebSocket,
    metrics: &Counters,
    mut attached: Attached,
    deadline: Instant,
) -> Result<Attached, End> {
    let session = &mut attached.session;
    for message in [
        ServerMsg::Welcome(session.welcome),
        ServerMsg::RegionBegin(session.begin),
    ] {
        let now = Instant::now();
        if now >= deadline {
            return Err(End::HandshakeTimeout);
        }
        if let Some(reason) = *session.revoked.borrow() {
            return Err(End::lease(reason));
        }
        let expires_at = session.input.expires_at();
        if now >= expires_at {
            return Err(End::lease(CloseReason::CredentialExpired));
        }
        let payload = encode_server(&message).map_err(|_| End::Unavailable)?;
        let send_deadline = deadline.min(now + WRITE_TIMEOUT).min(expires_at);
        tokio::select! {
            biased;
            _ = session.revoked.changed() => return Err(End::interrupted(observed_close(session))),
            _ = tokio::time::sleep_until(expires_at) => {
                return Err(End::interrupted(CloseReason::CredentialExpired));
            }
            result = write(socket, payload, send_deadline, metrics) => result?,
        }
    }
    Ok(attached)
}

pub(super) fn observed_close(session: &Session) -> CloseReason {
    session.revoked.borrow().unwrap_or_else(|| {
        if Instant::now() >= session.input.expires_at() {
            CloseReason::CredentialExpired
        } else {
            CloseReason::Detached
        }
    })
}

/// Axum's `send` includes the sink flush. A failed or timed-out write may
/// have reached TCP in part, so the caller drops the unusable socket.
pub(super) async fn write(
    socket: &mut WebSocket,
    bytes: Vec<u8>,
    deadline: Instant,
    metrics: &Counters,
) -> Result<(), End> {
    if Instant::now() >= deadline {
        return Err(End::ControlTimeout);
    }
    let length = bytes.len();
    let result = timeout_at(deadline, socket.send(Message::Binary(bytes.into()))).await;
    match result {
        Ok(Ok(())) => {
            metrics.sent(length);
            Ok(())
        }
        Ok(Err(_)) => Err(End::SocketFailure),
        Err(_) => Err(End::WriteTimeout),
    }
}

async fn close(socket: &mut WebSocket, metrics: &Counters, reason: End) {
    let deadline = Instant::now() + WRITE_TIMEOUT;
    if reason == End::Peer {
        // Tungstenite schedules the RFC reply on receipt of Close. The next
        // read flushes that reply without attempting a separate Close frame.
        let _ = timeout_at(deadline, socket.recv()).await;
        return;
    }
    let Some(code) = reason.close_code() else {
        return;
    };
    if let Some(protocol_error) = reason.protocol_error()
        && let Ok(bytes) = encode_server(&ServerMsg::ProtocolError(protocol_error))
        && write(socket, bytes, deadline, metrics).await.is_err()
    {
        return;
    }
    let _ = timeout_at(
        deadline,
        socket.send(Message::Close(Some(CloseFrame {
            code,
            reason: reason.close_text().into(),
        }))),
    )
    .await;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum End {
    Peer,
    ReceiveFailure,
    SocketFailure,
    WriteTimeout,
    ControlTimeout,
    ViewTimeout,
    IdleTimeout,
    HeartbeatTimeout,
    HandshakeTimeout,
    ShuttingDown,
    Lease { reason: CloseReason, writable: bool },
    Unavailable,
    RateLimited,
    Pressure,
    Protocol(ProtocolErrorCode),
}

impl End {
    pub(super) fn lease(reason: CloseReason) -> Self {
        Self::Lease {
            reason,
            writable: true,
        }
    }

    pub(super) fn interrupted(reason: CloseReason) -> Self {
        Self::Lease {
            reason,
            writable: false,
        }
    }

    pub(super) fn wire(error: WireError) -> Self {
        let code = match error {
            WireError::Version => ProtocolErrorCode::UnsupportedVersion,
            WireError::CatalogMismatch => ProtocolErrorCode::CatalogMismatch,
            WireError::Sequence => ProtocolErrorCode::SequenceViolation,
            _ => ProtocolErrorCode::Malformed,
        };
        Self::Protocol(code)
    }

    pub(super) fn unexpected(message: Option<Result<Message, axum::Error>>) -> Self {
        match message {
            None | Some(Ok(Message::Close(_))) => Self::Peer,
            Some(Err(_)) => Self::ReceiveFailure,
            Some(Ok(_)) => Self::Protocol(ProtocolErrorCode::Malformed),
        }
    }

    fn protocol_error(self) -> Option<ProtocolErrorCode> {
        match self {
            Self::Protocol(code) => Some(code),
            Self::RateLimited => Some(ProtocolErrorCode::RateLimited),
            Self::Unavailable => Some(ProtocolErrorCode::Unavailable),
            _ => None,
        }
    }

    fn close_code(self) -> Option<u16> {
        match self {
            Self::Peer
            | Self::ReceiveFailure
            | Self::SocketFailure
            | Self::Lease {
                writable: false, ..
            }
            | Self::WriteTimeout => None,
            Self::Lease {
                reason,
                writable: true,
            } => Some(match reason {
                CloseReason::Superseded => 4001,
                CloseReason::CredentialExpired => 4002,
                CloseReason::Detached => 4003,
                CloseReason::Draining => close_code::AWAY,
            }),
            Self::ShuttingDown => Some(close_code::AWAY),
            Self::Protocol(_) => Some(close_code::PROTOCOL),
            Self::Unavailable | Self::Pressure => Some(close_code::AGAIN),
            _ => Some(close_code::POLICY),
        }
    }

    fn close_text(self) -> &'static str {
        match self {
            Self::Lease { .. } | Self::ShuttingDown => self.label(),
            _ => "",
        }
    }

    /// C008-I08: labels are a fixed set and never include peer data.
    pub(super) const LABELS: [&'static str; END_REASONS] = [
        "peer",
        "receive_failure",
        "socket_failure",
        "write_timeout",
        "control_timeout",
        "view_timeout",
        "idle_timeout",
        "heartbeat_timeout",
        "handshake_timeout",
        "draining",
        "superseded",
        "credential_expired",
        "detached",
        "unavailable",
        "rate_limited",
        "queue_pressure",
        "protocol",
    ];

    const fn index(self) -> usize {
        match self {
            Self::Peer => 0,
            Self::ReceiveFailure => 1,
            Self::SocketFailure => 2,
            Self::WriteTimeout => 3,
            Self::ControlTimeout => 4,
            Self::ViewTimeout => 5,
            Self::IdleTimeout => 6,
            Self::HeartbeatTimeout => 7,
            Self::HandshakeTimeout => 8,
            Self::ShuttingDown
            | Self::Lease {
                reason: CloseReason::Draining,
                ..
            } => 9,
            Self::Lease {
                reason: CloseReason::Superseded,
                ..
            } => 10,
            Self::Lease {
                reason: CloseReason::CredentialExpired,
                ..
            } => 11,
            Self::Lease {
                reason: CloseReason::Detached,
                ..
            } => 12,
            Self::Unavailable => 13,
            Self::RateLimited => 14,
            Self::Pressure => 15,
            Self::Protocol(_) => 16,
        }
    }

    const fn label(self) -> &'static str {
        Self::LABELS[self.index()]
    }
}

impl Counters {
    fn finished(&self, reason: End) {
        self.ends[reason.index()].fetch_add(1, Relaxed);
        match reason {
            End::RateLimited => self.rate_limited.fetch_add(1, Relaxed),
            End::Pressure => self.queue_pressure.fetch_add(1, Relaxed),
            End::Protocol(_) | End::ReceiveFailure => self.protocol_errors.fetch_add(1, Relaxed),
            End::WriteTimeout
            | End::ControlTimeout
            | End::ViewTimeout
            | End::IdleTimeout
            | End::HeartbeatTimeout
            | End::HandshakeTimeout => self.timeouts.fetch_add(1, Relaxed),
            _ => 0,
        };
        tracing::trace!(reason = reason.label(), "Gameplay connection terminated");
    }

    pub(super) fn heartbeat(&self, elapsed: Duration) {
        self.rtt_samples.fetch_add(1, Relaxed);
        // A valid RTT is bounded by the current heartbeat deadline.
        self.rtt_total_micros
            .fetch_add(elapsed.as_micros() as u64, Relaxed);
        if let Ok(mut latency) = self.rtt.lock() {
            latency.record(elapsed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_lifecycle_has_distinct_bounded_websocket_closures() {
        // C008-I07/I08 and C010-I04/I07: a current peer can distinguish a
        // clean owner close from takeover or expiry when the socket can send.
        let metrics = Counters::default();
        for (reason, code, text) in [
            (CloseReason::Superseded, 4001, "superseded"),
            (CloseReason::CredentialExpired, 4002, "credential_expired"),
            (CloseReason::Detached, 4003, "detached"),
            (CloseReason::Draining, 1001, "draining"),
        ] {
            let writable = End::lease(reason);
            assert_eq!(writable.close_code(), Some(code));
            assert_eq!(writable.close_text(), text);
            let interrupted = End::interrupted(reason);
            assert_eq!(interrupted.close_code(), None);
            metrics.finished(interrupted);
            assert_eq!(metrics.ends[writable.index()].load(Relaxed), 1);
        }
    }
}
