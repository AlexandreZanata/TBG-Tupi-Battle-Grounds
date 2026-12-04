//! Retain the external WS and replay only inputs above the authority's confirmed sequence.

use super::{BARRIER, Count, Phase, Shared, bad};
use crate::{
    edge_wire::{FromRuntime, ToRuntime, read_response, write_request},
    transport::limits::{HANDSHAKE_TIMEOUT, WRITE_TIMEOUT},
};
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use futures_util::SinkExt;
use std::{collections::VecDeque, io, net::IpAddr, path::Path, sync::atomic::Ordering};
use tbg_world_protocol::{
    ClientMsg, ClientSequence, ProtocolErrorCode, ServerMsg, decode_client, encode_server,
};
use tokio::{
    net::{UnixStream, unix::OwnedWriteHalf},
    sync::{OwnedSemaphorePermit, mpsc},
    task::JoinHandle,
    time::{Instant, timeout},
};

struct Backend {
    writer: OwnedWriteHalf,
    incoming: mpsc::Receiver<FromRuntime>,
    pump: JoinHandle<()>,
}
impl Drop for Backend {
    fn drop(&mut self) {
        self.pump.abort();
    }
}
struct Attach {
    wire: Backend,
    ticket: [u8; 32],
    generation: u64,
    processed: u64,
}

enum AttachError {
    Rejected(ProtocolErrorCode),
    UnsupportedPlayerIdentities,
}

impl From<ProtocolErrorCode> for AttachError {
    fn from(code: ProtocolErrorCode) -> Self {
        Self::Rejected(code)
    }
}

async fn attach(path: &Path, request: ToRuntime) -> Result<Attach, AttachError> {
    timeout(HANDSHAKE_TIMEOUT, async {
        let mut stream = UnixStream::connect(path)
            .await
            .map_err(|_| ProtocolErrorCode::Unavailable)?;
        write_request(&mut stream, &request)
            .await
            .map_err(|_| ProtocolErrorCode::Unavailable)?;
        let (ticket, generation, processed) = match read_response(&mut stream).await {
            Ok(FromRuntime::Attached {
                ticket,
                generation,
                processed,
            }) => (ticket, generation, processed),
            Ok(FromRuntime::Rejected(1)) => return Err(ProtocolErrorCode::AdmissionDenied.into()),
            Ok(FromRuntime::Rejected(2)) => return Err(ProtocolErrorCode::CatalogMismatch.into()),
            Err(error)
                if error.kind() == io::ErrorKind::UnexpectedEof
                    && matches!(request, ToRuntime::OpenWithPlayerIdentities { .. }) =>
            {
                return Err(AttachError::UnsupportedPlayerIdentities);
            }
            _ => return Err(ProtocolErrorCode::Unavailable.into()),
        };
        let (mut reader, writer) = stream.into_split();
        let (tx, incoming) = mpsc::channel(8);
        // read_exact is not cancel-safe; a dedicated reader owns each complete IPC frame.
        let pump = tokio::spawn(async move {
            while let Ok(frame) = read_response(&mut reader).await {
                if tx.send(frame).await.is_err() {
                    break;
                }
            }
        });
        Ok(Attach {
            wire: Backend {
                writer,
                incoming,
                pump,
            },
            ticket,
            generation,
            processed,
        })
    })
    .await
    .unwrap_or(Err(ProtocolErrorCode::Unavailable.into()))
}

#[derive(Default)]
struct Inputs {
    sequence: ClientSequence,
    pending: VecDeque<(u64, Vec<u8>)>,
    committed: u64,
}
impl Inputs {
    fn remember(&mut self, raw: &[u8]) -> io::Result<bool> {
        let frame = decode_client(raw).map_err(|_| bad("invalid public frame"))?;
        self.sequence
            .observe(&frame)
            .map_err(|_| bad("public sequence discontinuity"))?;
        let seq = match frame {
            ClientMsg::Intent(i) => i.client_seq,
            ClientMsg::Resync(r) => r.client_seq,
            ClientMsg::Pong { .. } => return Ok(false),
            ClientMsg::Hello(_) => return Err(bad("repeated hello")),
        };
        if self.pending.len() >= 128 {
            return Err(bad("handoff input budget exhausted"));
        }
        self.pending.push_back((seq, raw.to_vec()));
        Ok(true)
    }
    fn confirm(&mut self, seq: u64) -> io::Result<()> {
        if seq < self.committed || seq >= self.sequence.next_expected() {
            return Err(bad(
                "authority returned an invalid sequence acknowledgement",
            ));
        }
        self.committed = seq;
        while self.pending.front().is_some_and(|(id, _)| *id <= seq) {
            self.pending.pop_front();
        }
        Ok(())
    }
}
async fn emit(ws: &mut WebSocket, msg: Message) -> io::Result<()> {
    timeout(WRITE_TIMEOUT, ws.send(msg))
        .await
        .map_err(|_| bad("public write expired"))?
        .map_err(io::Error::other)
}
async fn input(wire: &mut Backend, raw: Vec<u8>) -> io::Result<()> {
    timeout(
        WRITE_TIMEOUT,
        write_request(&mut wire.writer, &ToRuntime::Client(raw)),
    )
    .await
    .map_err(|_| bad("authority write expired"))?
}
async fn fail(ws: &mut WebSocket, code: ProtocolErrorCode) {
    if let Ok(msg) = encode_server(&ServerMsg::ProtocolError(code)) {
        let _ = emit(ws, Message::Binary(msg.into())).await;
    }
    let _ = emit(
        ws,
        Message::Close(Some(CloseFrame {
            code: 1013,
            reason: "world unavailable".into(),
        })),
    )
    .await;
}
pub(super) async fn run(
    edge: Shared,
    mut ws: WebSocket,
    ip: IpAddr,
    pending: OwnedSemaphorePermit,
    player_identities: bool,
) {
    let hello = match timeout(HANDSHAKE_TIMEOUT, ws.recv()).await {
        Ok(Some(Ok(Message::Binary(raw))))
            if matches!(decode_client(&raw), Ok(ClientMsg::Hello(_))) =>
        {
            raw.to_vec()
        }
        _ => {
            fail(&mut ws, ProtocolErrorCode::Malformed).await;
            return;
        }
    };
    let Ok((slot, admission)) = edge.serving().await else {
        fail(&mut ws, ProtocolErrorCode::Unavailable).await;
        return;
    };
    let Ok(_capacity) = edge.online.try_acquire() else {
        fail(&mut ws, ProtocolErrorCode::RateLimited).await;
        return;
    };
    let path = &edge.slots[slot].socket;
    let opened = if player_identities {
        match attach(
            path,
            ToRuntime::OpenWithPlayerIdentities {
                ip,
                hello: hello.clone(),
            },
        )
        .await
        {
            // An older authority closes the optional request before authenticating it.
            Err(AttachError::UnsupportedPlayerIdentities) => {
                attach(path, ToRuntime::Open { ip, hello }).await
            }
            result => result,
        }
    } else {
        attach(path, ToRuntime::Open { ip, hello }).await
    };
    let mut runtime = match opened {
        Ok(a) if a.processed == 0 => a,
        Ok(_) => {
            fail(&mut ws, ProtocolErrorCode::Unavailable).await;
            return;
        }
        Err(AttachError::Rejected(code)) => {
            fail(&mut ws, code).await;
            return;
        }
        Err(AttachError::UnsupportedPlayerIdentities) => {
            fail(&mut ws, ProtocolErrorCode::Unavailable).await;
            return;
        }
    };
    let _peer = Count::new(&edge.peers);
    drop(pending);
    drop(admission);
    let mut inputs = Inputs::default();
    let mut gone = false;
    let mut sent = 0;
    let mut routes = edge.route.subscribe();
    loop {
        tokio::select! {
            msg=ws.recv(), if !gone=>match msg{
                Some(Ok(Message::Binary(raw)))=>{
                    let Ok(sequenced)=inputs.remember(&raw) else{break};
                    if edge.route.borrow().phase==Phase::Serving {
                        if sequenced {if send_suffix(&mut runtime.wire,&inputs,&mut sent).await.is_err(){break;}}
                        else if input(&mut runtime.wire,raw.to_vec()).await.is_err(){break;}
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_)))=>{},
                Some(Ok(Message::Close(_)))=>{let _=timeout(WRITE_TIMEOUT,ws.flush()).await; if edge.route.borrow().phase==Phase::Serving{break;}gone=true;}
                _=>{if edge.route.borrow().phase==Phase::Serving{break;}gone=true;}
            },
            update=routes.changed()=>{
                if update.is_err(){break;}
                if edge.route.borrow().phase==Phase::Serving {
                    if gone || send_suffix(&mut runtime.wire,&inputs,&mut sent).await.is_err(){break;}
                }
            }
            frame=runtime.wire.incoming.recv()=>match frame{
                Some(FromRuntime::Server(raw))=>{
                    if !gone && emit(&mut ws,Message::Binary(raw.into())).await.is_err(){
                        if edge.route.borrow().phase==Phase::Serving{break;}gone=true;
                    }
                },
                Some(FromRuntime::Committed(seq))=>if inputs.confirm(seq).is_err(){break;},
                Some(FromRuntime::Frozen{processed})=>{
                    if inputs.confirm(processed).is_err(){break;}
                    let identity=(runtime.ticket,runtime.generation);drop(runtime);
                    match hold(&edge,&mut ws,&mut inputs,&mut gone,identity).await {
                        Ok(next) if !gone=>{runtime=next;sent=inputs.sequence.next_expected()-1;},
                        _=>break,
                    }
                }
                _=>break,
            }
        }
    }
}
async fn send_suffix(wire: &mut Backend, inputs: &Inputs, sent: &mut u64) -> io::Result<()> {
    for (seq, raw) in &inputs.pending {
        if *seq > *sent {
            input(wire, raw.clone()).await?;
            *sent = *seq;
        }
    }
    Ok(())
}

async fn hold(
    edge: &Shared,
    ws: &mut WebSocket,
    inputs: &mut Inputs,
    gone: &mut bool,
    identity: ([u8; 32], u64),
) -> io::Result<Attach> {
    let _frozen = Count::new(&edge.frozen);
    let mut route = edge.route.subscribe();
    let mut staged: Option<(u64, Attach)> = None;
    let mut attempted = None;
    let until = Instant::now() + BARRIER * 3;
    loop {
        let current = route.borrow_and_update().clone();
        if matches!(current.phase, Phase::Restoring | Phase::Reattaching)
            && attempted != Some(current.generation)
        {
            attempted = Some(current.generation);
            // The old ticket remains available for an abort until all peers have been resumed.
            if current.phase == Phase::Reattaching {
                // Release any surviving private binding in this selected generation.
                // The public socket and its uncommitted suffix remain owned here.
                staged.take();
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
            let candidate = attach(
                &edge.slots[current.active].socket,
                ToRuntime::Resume {
                    ticket: identity.0,
                    generation: identity.1,
                },
            )
            .await;
            if let Ok(next) = candidate
                && next.generation == identity.1
                && next.processed == inputs.committed
            {
                staged = Some((current.generation, next));
                current.attached.fetch_add(1, Ordering::SeqCst);
            } else {
                current.attach_failed.store(true, Ordering::SeqCst);
            }
        }
        if current.phase == Phase::Serving
            && let Some((generation, mut next)) = staged.take()
        {
            if current.generation != generation {
                return Err(bad("unexpected route after attachment"));
            }
            if !*gone {
                for (_, raw) in &inputs.pending {
                    input(&mut next.wire, raw.clone()).await?;
                }
            }
            return Ok(next);
        }
        tokio::select! {
            _=tokio::time::sleep_until(until)=>return Err(bad("external session handoff expired")),
            updated=route.changed()=>{updated.map_err(|_|bad("edge stopped"))?;}
            msg=ws.recv(),if !*gone=>match msg {
                Some(Ok(Message::Binary(raw)))=>if inputs.remember(&raw).is_err(){*gone=true;},
                Some(Ok(Message::Ping(_) | Message::Pong(_)))=>{},
                _=>*gone=true,
            },
        }
    }
}
