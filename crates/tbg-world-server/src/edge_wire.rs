//! Bounded private framing between the persistent gameplay edge and the fenced authority.

use std::{
    io::{self, ErrorKind},
    net::{IpAddr, Ipv6Addr},
};
use tbg_world_protocol::{MAX_CLIENT_FRAME, MAX_SERVER_FRAME};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Increment on an incompatible framing or lifecycle change before publishing a release.
pub const EDGE_WIRE_VERSION: u16 = 1;

pub const MAX_FRAME: usize = MAX_SERVER_FRAME + 128;

pub enum ToRuntime {
    Open { ip: IpAddr, hello: Vec<u8> },
    OpenWithPlayerIdentities { ip: IpAddr, hello: Vec<u8> },
    Resume { ticket: [u8; 32], generation: u64 },
    Client(Vec<u8>),
    Freeze,
    Abort,
    Activate,
    Status,
}
pub enum FromRuntime {
    Attached {
        ticket: [u8; 32],
        generation: u64,
        processed: u64,
    },
    Server(Vec<u8>),
    Frozen {
        processed: u64,
    },
    Rejected(u8),
    Committed(u64),
    Sealed,
    Running,
    RestorePending,
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid private gameplay frame")
}

async fn packet<R: AsyncRead + Unpin>(r: &mut R, max: usize) -> io::Result<(u8, Vec<u8>)> {
    let size = r.read_u32().await? as usize;
    if !(1..=max).contains(&size) {
        return Err(invalid());
    }
    let tag = r.read_u8().await?;
    let mut body = vec![0; size - 1];
    r.read_exact(&mut body).await?;
    Ok((tag, body))
}
async fn send<W: AsyncWrite + Unpin>(w: &mut W, tag: u8, parts: &[&[u8]]) -> io::Result<()> {
    let size = 1 + parts.iter().map(|p| p.len()).sum::<usize>();
    if size > MAX_FRAME {
        return Err(invalid());
    }
    w.write_u32(size as u32).await?;
    w.write_u8(tag).await?;
    for part in parts {
        w.write_all(part).await?;
    }
    w.flush().await
}
fn number(raw: &[u8]) -> io::Result<u64> {
    Ok(u64::from_be_bytes(raw.try_into().map_err(|_| invalid())?))
}
pub async fn read_request<R: AsyncRead + Unpin>(r: &mut R) -> io::Result<ToRuntime> {
    let (tag, mut body) = packet(r, MAX_CLIENT_FRAME + 17).await?;
    match (tag, body.len()) {
        (1 | 4, n) if (17..=MAX_CLIENT_FRAME + 16).contains(&n) => {
            let hello = body.split_off(16);
            let ip = IpAddr::V6(Ipv6Addr::from(
                <[u8; 16]>::try_from(body.as_slice()).map_err(|_| invalid())?,
            ))
            .to_canonical();
            Ok(if tag == 4 {
                ToRuntime::OpenWithPlayerIdentities { ip, hello }
            } else {
                ToRuntime::Open { ip, hello }
            })
        }
        (2, 40) => Ok(ToRuntime::Resume {
            ticket: body[..32].try_into().map_err(|_| invalid())?,
            generation: number(&body[32..])?,
        }),
        (3, 1..=MAX_CLIENT_FRAME) => Ok(ToRuntime::Client(body)),
        (0x11, 0) => Ok(ToRuntime::Freeze),
        (0x12, 0) => Ok(ToRuntime::Abort),
        (0x13, 0) => Ok(ToRuntime::Activate),
        (0x14, 0) => Ok(ToRuntime::Status),
        _ => Err(invalid()),
    }
}
pub async fn write_request<W: AsyncWrite + Unpin>(w: &mut W, msg: &ToRuntime) -> io::Result<()> {
    match msg {
        ToRuntime::Open { ip, hello } | ToRuntime::OpenWithPlayerIdentities { ip, hello }
            if !hello.is_empty() && hello.len() <= MAX_CLIENT_FRAME =>
        {
            let ip = match ip {
                IpAddr::V4(v) => v.to_ipv6_mapped(),
                IpAddr::V6(v) => *v,
            };
            let tag = if matches!(msg, ToRuntime::OpenWithPlayerIdentities { .. }) {
                4
            } else {
                1
            };
            send(w, tag, &[&ip.octets(), hello]).await
        }
        ToRuntime::Resume { ticket, generation } => {
            send(w, 2, &[ticket, &generation.to_be_bytes()]).await
        }
        ToRuntime::Client(raw) if !raw.is_empty() && raw.len() <= MAX_CLIENT_FRAME => {
            send(w, 3, &[raw]).await
        }
        ToRuntime::Freeze => send(w, 0x11, &[]).await,
        ToRuntime::Abort => send(w, 0x12, &[]).await,
        ToRuntime::Activate => send(w, 0x13, &[]).await,
        ToRuntime::Status => send(w, 0x14, &[]).await,
        _ => Err(invalid()),
    }
}
pub async fn read_response<R: AsyncRead + Unpin>(r: &mut R) -> io::Result<FromRuntime> {
    let (tag, body) = packet(r, MAX_FRAME).await?;
    match (tag, body.len()) {
        (0x81, 48) => Ok(FromRuntime::Attached {
            ticket: body[..32].try_into().map_err(|_| invalid())?,
            generation: number(&body[32..40])?,
            processed: number(&body[40..])?,
        }),
        (0x82, 1..=MAX_SERVER_FRAME) => Ok(FromRuntime::Server(body)),
        (0x83, 8) => Ok(FromRuntime::Frozen {
            processed: number(&body)?,
        }),
        (0x84, 1) => Ok(FromRuntime::Rejected(body[0])),
        (0x85, 8) => Ok(FromRuntime::Committed(number(&body)?)),
        (0x91, 0) => Ok(FromRuntime::Sealed),
        (0x92, 0) => Ok(FromRuntime::Running),
        (0x93, 0) => Ok(FromRuntime::RestorePending),
        _ => Err(invalid()),
    }
}
pub async fn write_response<W: AsyncWrite + Unpin>(w: &mut W, msg: &FromRuntime) -> io::Result<()> {
    match msg {
        FromRuntime::Attached {
            ticket,
            generation,
            processed,
        } => {
            send(
                w,
                0x81,
                &[ticket, &generation.to_be_bytes(), &processed.to_be_bytes()],
            )
            .await
        }
        FromRuntime::Server(raw) if !raw.is_empty() && raw.len() <= MAX_SERVER_FRAME => {
            send(w, 0x82, &[raw]).await
        }
        FromRuntime::Frozen { processed } => send(w, 0x83, &[&processed.to_be_bytes()]).await,
        FromRuntime::Rejected(reason) => send(w, 0x84, &[&[*reason]]).await,
        FromRuntime::Committed(seq) => send(w, 0x85, &[&seq.to_be_bytes()]).await,
        FromRuntime::Sealed => send(w, 0x91, &[]).await,
        FromRuntime::Running => send(w, 0x92, &[]).await,
        FromRuntime::RestorePending => send(w, 0x93, &[]).await,
        _ => Err(invalid()),
    }
}
