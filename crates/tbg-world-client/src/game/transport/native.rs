//! Native WebSocket driver. All socket I/O runs on one bounded worker.

use std::{
    sync::{Arc, Mutex, TryLockError},
    thread,
};

use futures_util::{SinkExt, StreamExt};
use tbg_world_protocol::{ClientMsg, Hello, MAX_SERVER_FRAME};
use tokio::{
    net::TcpStream,
    runtime::Builder,
    sync::{mpsc, oneshot},
    time::{Instant, sleep_until, timeout, timeout_at},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{Error, Message, protocol::WebSocketConfig},
};

use super::{
    CloseCause, Event, HANDSHAKE_TIMEOUT, Inbox, SendError, TransportError, WRITE_TIMEOUT,
    active_envelope, initial_envelope,
};

const OUTBOUND_CAPACITY: usize = 8;
const READ_BUFFER: usize = 4 * 1024;
const MAX_WRITE_BUFFER: usize = 16 * 1024;
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub(crate) struct Connection {
    inbox: Arc<Mutex<Inbox>>,
    outbound: mpsc::Sender<Pending>,
    stop: Option<oneshot::Sender<()>>,
}

struct Pending {
    bytes: Vec<u8>,
    deadline: Instant,
}

impl Connection {
    pub(crate) fn open(endpoint: &str, hello: Hello) -> Result<Self, TransportError> {
        let hello = initial_envelope(endpoint, hello)?;
        let endpoint = endpoint.to_owned();
        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let worker_inbox = Arc::clone(&inbox);
        let (outbound, outgoing) = mpsc::channel(OUTBOUND_CAPACITY);
        let (stop, stopping) = oneshot::channel();
        thread::Builder::new()
            .name("origins-websocket".to_owned())
            .spawn(move || {
                let reason = Builder::new_current_thread()
                    .enable_io()
                    .enable_time()
                    .build()
                    .map_err(|_| CloseCause::Unavailable)
                    .and_then(|runtime| {
                        runtime.block_on(drive(&endpoint, hello, &worker_inbox, outgoing, stopping))
                    })
                    .err()
                    .unwrap_or(CloseCause::PeerClosed);
                if let Ok(mut inbox) = worker_inbox.lock() {
                    inbox.finish(reason);
                }
            })
            .map_err(|_| TransportError::Unavailable)?;
        Ok(Self {
            inbox,
            outbound,
            stop: Some(stop),
        })
    }

    pub(crate) fn try_send(&mut self, message: &ClientMsg) -> Result<(), SendError> {
        self.inbox
            .try_lock()
            .map_err(|error| match error {
                TryLockError::WouldBlock => SendError::Busy,
                TryLockError::Poisoned(_) => SendError::Closed,
            })?
            .can_send()?;
        let pending = Pending {
            bytes: active_envelope(message)?,
            deadline: Instant::now() + WRITE_TIMEOUT,
        };
        self.outbound
            .try_send(pending)
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => SendError::Busy,
                mpsc::error::TrySendError::Closed(_) => SendError::Closed,
            })
    }

    pub(crate) fn poll(&mut self) -> Option<Event> {
        self.inbox.try_lock().ok()?.poll()
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

async fn drive(
    endpoint: &str,
    hello: Vec<u8>,
    inbox: &Mutex<Inbox>,
    mut outgoing: mpsc::Receiver<Pending>,
    mut stopping: oneshot::Receiver<()>,
) -> Result<(), CloseCause> {
    let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    let mut socket = tokio::select! {
        biased;
        _ = &mut stopping => return Ok(()),
        result = connect(endpoint, deadline) => result?,
    };
    let send_deadline = deadline.min(Instant::now() + WRITE_TIMEOUT);
    tokio::select! {
        biased;
        _ = &mut stopping => return Ok(()),
        result = send(&mut socket, hello, send_deadline) => result?,
    };
    let mut awaiting_welcome = true;
    loop {
        tokio::select! {
            biased;
            _ = &mut stopping => break,
            _ = sleep_until(deadline), if awaiting_welcome => return Err(CloseCause::TimedOut),
            incoming = socket.next() => {
                match incoming {
                    Some(Ok(Message::Binary(bytes))) => {
                        let mut queue = inbox.lock().map_err(|_| CloseCause::Unavailable)?;
                        queue.receive(&bytes)?;
                        awaiting_welcome = !queue.welcomed;
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Close(frame))) => {
                        // Reading the peer close queued its RFC reply in Tungstenite.
                        let _ = timeout(WRITE_TIMEOUT, socket.flush()).await;
                        return Err(frame.map_or(CloseCause::PeerClosed, |frame| {
                            CloseCause::from_code(frame.code.into())
                        }));
                    }
                    Some(Ok(_)) => return Err(CloseCause::Protocol),
                    Some(Err(error)) => return Err(socket_error(&error)),
                    None => break,
                }
            }
            pending = outgoing.recv(), if !awaiting_welcome => {
                let Some(pending) = pending else { break };
                tokio::select! {
                    biased;
                    // A cancelled flush may have reached TCP in part.
                    _ = &mut stopping => return Ok(()),
                    result = send(&mut socket, pending.bytes, pending.deadline) => result?,
                }
            }
        }
    }
    let _ = timeout(WRITE_TIMEOUT, socket.close(None)).await;
    Ok(())
}

async fn connect(endpoint: &str, deadline: Instant) -> Result<Socket, CloseCause> {
    // Install once per process; a second call only reports the existing provider.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let config = WebSocketConfig::default()
        .read_buffer_size(READ_BUFFER)
        .write_buffer_size(0)
        .max_write_buffer_size(MAX_WRITE_BUFFER)
        .max_frame_size(Some(MAX_SERVER_FRAME))
        .max_message_size(Some(MAX_SERVER_FRAME));
    timeout_at(
        deadline,
        connect_async_with_config(
            format!("{endpoint}?{}", tbg_world_protocol::PLAYER_IDENTITY_QUERY),
            Some(config),
            true,
        ),
    )
    .await
    .map_err(|_| CloseCause::TimedOut)?
    .map(|(socket, _)| socket)
    .map_err(|error| socket_error(&error))
}

async fn send(socket: &mut Socket, bytes: Vec<u8>, deadline: Instant) -> Result<(), CloseCause> {
    if Instant::now() >= deadline {
        return Err(CloseCause::TimedOut);
    }
    timeout_at(deadline, socket.send(Message::Binary(bytes.into())))
        .await
        .map_err(|_| CloseCause::TimedOut)?
        .map_err(|error| socket_error(&error))
}

fn socket_error(error: &Error) -> CloseCause {
    match error {
        Error::Protocol(_) | Error::Capacity(_) | Error::Utf8(_) => CloseCause::Protocol,
        Error::WriteBufferFull(_) => CloseCause::BufferFull,
        Error::ConnectionClosed | Error::AlreadyClosed => CloseCause::PeerClosed,
        _ => CloseCause::Unavailable,
    }
}
