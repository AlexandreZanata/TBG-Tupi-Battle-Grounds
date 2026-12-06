//! Local-only transport between the durable WebSocket edge and the current gameplay authority.

use super::{
    Ingress, Transport,
    active::Driver,
    connection::{End, account_revoked},
    limits::{ACTIVE_CONNECTIONS, HANDSHAKE_TIMEOUT, PENDING_HANDSHAKES, WRITE_TIMEOUT},
    socket::Socket,
};
use crate::{
    config::Admission,
    edge_wire::{self, FromRuntime, ToRuntime},
    persistence::credential_digest,
    runtime::{Session, cutover::Peer},
};
use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tbg_world_protocol::{ServerMsg, WireError, decode_hello, encode_server};
use tokio::{
    net::{UnixListener, UnixStream, unix::OwnedWriteHalf},
    sync::{OwnedSemaphorePermit, mpsc, oneshot, watch},
    task::{JoinHandle, JoinSet},
    time::{Instant, timeout, timeout_at},
};

pub(crate) struct Endpoint {
    listener: UnixListener,
    path: PathBuf,
    identity: (u64, u64),
}
impl Endpoint {
    pub async fn bind(path: &Path) -> io::Result<Self> {
        let root = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let info = fs::symlink_metadata(root)?;
        if !info.is_dir() || info.permissions().mode() & 0o022 != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let listener = match UnixListener::bind(path) {
            Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
                // The database owner is already fenced. A SIGKILL can leave the previous
                // socket's directory entry behind even after its kernel listener has gone.
                let stale = fs::symlink_metadata(path)?;
                if !stale.file_type().is_socket() {
                    return Err(err);
                }
                let probe = timeout(HANDSHAKE_TIMEOUT, UnixStream::connect(path)).await;
                if !matches!(probe, Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionRefused) {
                    return Err(err);
                }
                let current = fs::symlink_metadata(path)?;
                if (stale.dev(), stale.ino()) != (current.dev(), current.ino()) {
                    return Err(err);
                }
                fs::remove_file(path)?;
                UnixListener::bind(path)?
            }
            result => result?,
        };
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        let bound = fs::symlink_metadata(path)?;
        Ok(Self {
            listener,
            path: path.to_owned(),
            identity: (bound.dev(), bound.ino()),
        })
    }
    pub async fn run(
        self,
        transport: Transport,
        mut shutdown: watch::Receiver<bool>,
    ) -> io::Result<()> {
        let mut tasks = JoinSet::new();
        loop {
            tokio::select! {
                biased;
                _ = shutdown.wait_for(|stopped| *stopped) => break,
                Some(_) = tasks.join_next() => {},
                accepted = self.listener.accept() => {
                    let (socket, _) = accepted?;
                    if tasks.len() < ACTIVE_CONNECTIONS + PENDING_HANDSHAKES + 4 {
                        let state = transport.state.clone();
                        tasks.spawn(async move { let _ = serve(socket, state).await; });
                    }
                }
            }
        }
        tasks.shutdown().await;
        Ok(())
    }
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.path)
            .is_ok_and(|m| m.file_type().is_socket() && (m.dev(), m.ino()) == self.identity)
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) struct Channel {
    read: mpsc::Receiver<Vec<u8>>,
    writer: OwnedWriteHalf,
    task: JoinHandle<()>,
    ended: oneshot::Receiver<()>,
}
impl Channel {
    fn new(socket: UnixStream) -> Self {
        let (mut read, writer) = socket.into_split();
        let (tx, rx) = mpsc::channel(8);
        let (done, ended) = oneshot::channel();
        // read_exact is not cancellation-safe. A dedicated bounded reader keeps partial frames
        // intact when the gameplay driver concurrently writes views or reliable controls.
        let task = tokio::spawn(async move {
            while let Ok(ToRuntime::Client(bytes)) = edge_wire::read_request(&mut read).await {
                if tx.send(bytes).await.is_err() {
                    break;
                }
            }
            let _ = done.send(());
        });
        Self {
            ended,
            read: rx,
            writer,
            task,
        }
    }
    pub async fn read(&mut self) -> Option<Vec<u8>> {
        self.read.recv().await
    }
    pub async fn send(&mut self, message: FromRuntime, until: Instant) -> Result<(), End> {
        timeout_at(until, edge_wire::write_response(&mut self.writer, &message))
            .await
            .map_err(|_| End::WriteTimeout)?
            .map_err(|_| End::SocketFailure)
    }
}
impl Drop for Channel {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Binding {
    session: Session,
    peer: Peer,
    processed: u64,
    resumed: Option<Arc<AtomicBool>>,
    _permit: OwnedSemaphorePermit,
}
impl Drop for Binding {
    fn drop(&mut self) {
        self.session.input.close();
        if let Some(attached) = &self.resumed {
            attached.store(false, Ordering::Release);
        }
    }
}

async fn serve(mut socket: UnixStream, state: Arc<Ingress>) -> io::Result<()> {
    let request = timeout(HANDSHAKE_TIMEOUT, edge_wire::read_request(&mut socket))
        .await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    let player_identities = matches!(request, ToRuntime::OpenWithPlayerIdentities { .. });
    let bootstrap = match request {
        ToRuntime::Status => {
            use crate::runtime::cutover::AuthorityStatus as Status;
            let response = match state.world.authority_status().await {
                Some(Status::Live) => FromRuntime::Running,
                Some(Status::Sealed) => FromRuntime::Sealed,
                Some(Status::Restoring) => FromRuntime::RestorePending,
                _ => FromRuntime::Rejected(3),
            };
            return bounded_write(&mut socket, &response).await;
        }
        ToRuntime::Freeze => {
            return control(&mut socket, state.world.freeze().await, FromRuntime::Sealed).await;
        }
        ToRuntime::Abort => {
            return control(
                &mut socket,
                state.world.abort_freeze().await,
                FromRuntime::Running,
            )
            .await;
        }
        ToRuntime::Activate => {
            return control(
                &mut socket,
                state.world.activate().await,
                FromRuntime::Running,
            )
            .await;
        }
        ToRuntime::Open { ip, hello } | ToRuntime::OpenWithPlayerIdentities { ip, hello } => {
            if state.admission == Admission::Closed
                || !state
                    .ip_attempts
                    .lock()
                    .is_ok_and(|mut t| t.acquire(ip, Instant::now()))
            {
                Err(1)
            } else {
                open(&state, &hello, player_identities).await
            }
        }
        ToRuntime::Resume { ticket, generation } => resume(&state, ticket, generation).await,
        ToRuntime::Client(_) => Err(1),
    };
    let mut binding = match bootstrap {
        Ok(binding) => binding,
        Err(reason) => return bounded_write(&mut socket, &FromRuntime::Rejected(reason)).await,
    };
    let generation = binding.session.welcome.session_generation;
    let mut revocations = state.accounts.revocations.subscribe();
    if let Some(attached) = &binding.resumed {
        // The edge can request ACTIVATE the instant its read of Attached completes.
        attached.store(true, Ordering::Release);
    }
    bounded_write(
        &mut socket,
        &FromRuntime::Attached {
            ticket: binding.peer.ticket,
            generation,
            processed: binding.processed,
        },
    )
    .await?;
    if binding.resumed.is_none() {
        for msg in [
            ServerMsg::Welcome(binding.session.welcome),
            ServerMsg::RegionBegin(binding.session.begin),
        ] {
            let payload = encode_server(&msg).map_err(|_| io::ErrorKind::InvalidData)?;
            bounded_write(&mut socket, &FromRuntime::Server(payload)).await?;
        }
    }
    let mut channel = Channel::new(socket);
    if binding.resumed.is_some() {
        let mut health = state.world.health.clone();
        tokio::select! {
            biased;
            _ = &mut channel.ended => return Ok(()),
            _ = account_revoked(&mut revocations, binding.peer.credential) => return Ok(()),
            _ = tokio::time::sleep_until(binding.session.input.expires_at()) => return Ok(()),
            result = health.wait_for(|s| s.accepting) => {
                if result.is_err() { return Ok(()); }
            },
        }
    }
    let mut channel = Socket::Private(channel);
    let mut driver = Driver::new(binding.session.begin.region_epoch, Instant::now());
    tokio::select! {
        _ = account_revoked(&mut revocations, binding.peer.credential) => {},
        _ = driver.run(&mut channel, &mut binding.session, &state.metrics) => {},
    }
    Ok(())
}
async fn open(state: &Ingress, hello: &[u8], player_identities: bool) -> Result<Binding, u8> {
    let _pending = state.pending.clone().try_acquire_owned().map_err(|_| 3)?;
    let hello = decode_hello(hello, &state.world.catalog_digest()).map_err(|e| {
        if e == WireError::CatalogMismatch || e == WireError::Version {
            2
        } else {
            1
        }
    })?;
    let credential = credential_digest(&hello.dev_credential);
    if !state
        .token_attempts
        .lock()
        .is_ok_and(|mut t| t.acquire(credential, Instant::now()))
    {
        return Err(3);
    }
    let auth = state
        .database
        .authenticate_digest(credential)
        .await
        .map_err(|_| 1)?;
    let permit = state.active.clone().try_acquire_owned().map_err(|_| 3)?;
    let mut ticket = [0; 32];
    getrandom::fill(&mut ticket).map_err(|_| 3)?;
    let peer = Peer { ticket, credential };
    let session = state
        .world
        .attach_with_peer(auth, Some(peer), player_identities)
        .await
        .map_err(|_| 3)?;
    Ok(Binding {
        session,
        peer,
        processed: 0,
        resumed: None,
        _permit: permit,
    })
}
async fn resume(state: &Ingress, ticket: [u8; 32], generation: u64) -> Result<Binding, u8> {
    let permit = state.active.clone().try_acquire_owned().map_err(|_| 3)?;
    let ready = state.world.resume_edge(ticket, generation).await.ok_or(1)?;
    let auth = state
        .database
        .authenticate_digest(ready.credential)
        .await
        .map_err(|_| 1)?;
    if auth.character.character.get() != ready.session.welcome.character_id
        || auth.character.world.get() != ready.session.welcome.world_id
    {
        return Err(1);
    }
    Ok(Binding {
        session: ready.session,
        peer: Peer {
            ticket,
            credential: ready.credential,
        },
        processed: ready.processed,
        resumed: Some(ready.attached),
        _permit: permit,
    })
}
async fn bounded_write(socket: &mut UnixStream, reply: &FromRuntime) -> io::Result<()> {
    timeout(WRITE_TIMEOUT, edge_wire::write_response(socket, reply))
        .await
        .map_err(|_| io::ErrorKind::TimedOut)?
}
async fn control(socket: &mut UnixStream, ok: bool, success: FromRuntime) -> io::Result<()> {
    bounded_write(
        socket,
        &if ok {
            success
        } else {
            FromRuntime::Rejected(3)
        },
    )
    .await
}
