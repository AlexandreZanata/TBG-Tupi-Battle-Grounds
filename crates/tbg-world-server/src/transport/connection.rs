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
    runtime::{AdmitError, Session},
};

use super::{
    Ingress,
    active::Driver,
    limits::{Budget, WRITE_TIMEOUT},
    metrics::{Counters, END_REASONS},
};

struct Attached {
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
) {
    let metrics = Arc::clone(&state.metrics);
    let mut shutdown = state.shutdown.subscribe();
    let opened = tokio::select! {
        biased;
        _ = shutdown.wait_for(|stopping| *stopping) => Err(End::ShuttingDown),
        outcome = timeout_at(deadline, authenticate(&mut socket, &state)) => {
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
            let reason = driver
                .run(&mut socket, &mut attached.session, &metrics)
                .await;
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

async fn authenticate(socket: &mut WebSocket, state: &Ingress) -> Result<Attached, End> {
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
    let session = state
        .world
        .attach(authenticated)
        .await
        .map_err(|error| match error {
            AdmitError::Busy => End::Pressure,
            AdmitError::Unavailable | AdmitError::InvalidLocation => End::Unavailable,
        })?;
    Ok(Attached {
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
        if *session.revoked.borrow() || now >= session.input.expires_at() {
            return Err(End::LeaseEnded);
        }
        let payload = encode_server(&message).map_err(|_| End::Unavailable)?;
        let send_deadline = deadline
            .min(now + WRITE_TIMEOUT)
            .min(session.input.expires_at());
        tokio::select! {
            biased;
            _ = session.revoked.changed() => return Err(End::WriteInterrupted),
            result = write(socket, payload, send_deadline, metrics) => result?,
        }
    }
    Ok(attached)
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
            reason: "".into(),
        }))),
    )
    .await;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum End {
    Peer,
    ReceiveFailure,
    SocketFailure,
    WriteInterrupted,
    WriteTimeout,
    ControlTimeout,
    ViewTimeout,
    IdleTimeout,
    HeartbeatTimeout,
    HandshakeTimeout,
    ShuttingDown,
    LeaseEnded,
    Unavailable,
    RateLimited,
    Pressure,
    Protocol(ProtocolErrorCode),
}

impl End {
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
            Self::LeaseEnded => Some(ProtocolErrorCode::AdmissionDenied),
            Self::Unavailable => Some(ProtocolErrorCode::Unavailable),
            _ => None,
        }
    }

    fn close_code(self) -> Option<u16> {
        match self {
            Self::Peer
            | Self::ReceiveFailure
            | Self::SocketFailure
            | Self::WriteInterrupted
            | Self::WriteTimeout => None,
            Self::ShuttingDown => Some(close_code::AWAY),
            Self::Protocol(_) => Some(close_code::PROTOCOL),
            Self::Unavailable | Self::Pressure => Some(close_code::AGAIN),
            _ => Some(close_code::POLICY),
        }
    }

    /// C008-I08: the closed label set, in the order `index` selects from.
    pub(super) const LABELS: [&'static str; END_REASONS] = [
        "peer",
        "receive_failure",
        "socket_failure",
        "write_interrupted",
        "write_timeout",
        "control_timeout",
        "view_timeout",
        "idle_timeout",
        "heartbeat_timeout",
        "handshake_timeout",
        "shutting_down",
        "lease_ended",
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
            Self::WriteInterrupted => 3,
            Self::WriteTimeout => 4,
            Self::ControlTimeout => 5,
            Self::ViewTimeout => 6,
            Self::IdleTimeout => 7,
            Self::HeartbeatTimeout => 8,
            Self::HandshakeTimeout => 9,
            Self::ShuttingDown => 10,
            Self::LeaseEnded => 11,
            Self::Unavailable => 12,
            Self::RateLimited => 13,
            Self::Pressure => 14,
            Self::Protocol(_) => 15,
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
    }
}
