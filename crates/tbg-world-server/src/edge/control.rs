//! Coordinate the fence, private session attachment and concurrent HTTP admissions.

use super::{BARRIER, Phase, Route, Shared, accounts, bad, private_parent, route_name};
use crate::edge_wire::{FromRuntime, ToRuntime, read_response, write_request};
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use std::{
    io,
    os::unix::fs::{FileTypeExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    time::{sleep, timeout},
};

pub(super) fn bind(path: &Path) -> io::Result<UnixListener> {
    private_parent(path)?;
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if !meta.file_type().is_socket() || std::os::unix::net::UnixStream::connect(path).is_ok() {
            return Err(bad("edge admin path is already in use"));
        }
        std::fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}
pub(super) async fn serve(
    listener: UnixListener,
    edge: Shared,
    state_path: PathBuf,
) -> io::Result<()> {
    let capacity = Arc::new(tokio::sync::Semaphore::new(8));
    loop {
        let (stream, _) = listener.accept().await?;
        let Ok(permit) = Arc::clone(&capacity).try_acquire_owned() else {
            continue;
        };
        let edge = Arc::clone(&edge);
        let path = state_path.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let (r, mut w) = stream.into_split();
            let mut line = String::new();
            if !matches!(
                timeout(
                    Duration::from_secs(2),
                    BufReader::new(r.take(128)).read_line(&mut line)
                )
                .await,
                Ok(Ok(1..=96))
            ) {
                return;
            }
            let result = command(&edge, line.trim(), &path).await;
            let answer = result.unwrap_or_else(|e| format!("ERR {e}"));
            let _ = w.write_all(format!("{answer}\n").as_bytes()).await;
        });
    }
}
async fn internal(path: &Path, msg: ToRuntime) -> io::Result<FromRuntime> {
    let mut s = UnixStream::connect(path).await?;
    write_request(&mut s, &msg).await?;
    read_response(&mut s).await
}
async fn ready(edge: &Shared, target: usize) -> io::Result<()> {
    let req = Request::builder()
        .uri("/health")
        .header("host", "localhost")
        .body(Body::empty())
        .map_err(io::Error::other)?;
    let response = accounts::exchange(edge.slots[target].health, req).await?;
    let status = response.status();
    let body = to_bytes(response.into_body(), 128)
        .await
        .map_err(io::Error::other)?;
    if status == StatusCode::OK && body.trim_ascii() == b"ready" {
        Ok(())
    } else {
        Err(bad("authority health is not ready"))
    }
}

fn status(edge: &Shared) -> String {
    let r = edge.route.borrow();
    let phase = match r.phase {
        Phase::Serving => "serving",
        Phase::Holding => "holding",
        Phase::Sealed => "sealed",
        Phase::Restoring => "restoring",
        Phase::Activating | Phase::Reattaching => "activating",
    };
    format!(
        "OK {phase} {} peers={} frozen={} attached={}",
        route_name(r.active),
        edge.peers.load(Ordering::SeqCst),
        edge.frozen.load(Ordering::SeqCst),
        r.attached.load(Ordering::SeqCst)
    )
}
async fn command(edge: &Shared, cmd: &str, file: &Path) -> io::Result<String> {
    if cmd == "STATUS" {
        return Ok(status(edge));
    }
    let _serial = edge
        .admin
        .try_lock()
        .map_err(|_| bad("another edge operation is active"))?;
    timeout(BARRIER, async {
        match cmd {
            "HOLD" => hold(edge).await?,
            "SWITCH a" => restore(edge, 0, false, file).await?,
            "SWITCH b" => restore(edge, 1, false, file).await?,
            "COLD a" => cold(edge, 0, file).await?,
            "COLD b" => cold(edge, 1, file).await?,
            "ABORT" => {
                let old = edge.route.borrow().origin;
                restore(edge, old, true, file).await?;
            }
            _ => return Err(bad("unknown edge command")),
        }
        Ok(status(edge))
    })
    .await
    .map_err(|_| bad("edge barrier timed out; admissions stay held"))?
}
async fn wait_equal(a: &AtomicUsize, b: &AtomicUsize) {
    while a.load(Ordering::SeqCst) != b.load(Ordering::SeqCst) {
        sleep(Duration::from_millis(10)).await;
    }
}
async fn hold(edge: &Shared) -> io::Result<()> {
    let r = edge.route.borrow().clone();
    if r.phase == Phase::Sealed {
        return Ok(());
    }
    if r.phase != Phase::Serving && r.phase != Phase::Holding {
        return Err(bad("authority is changing"));
    }
    edge.route.send_modify(|r| {
        r.phase = Phase::Holding;
        r.origin = r.active;
    });
    let _drained = edge.admission.write().await;
    match internal(&edge.slots[r.active].socket, ToRuntime::Freeze).await? {
        FromRuntime::Sealed => {}
        FromRuntime::Rejected(3) => {
            edge.route.send_modify(|r| r.phase = Phase::Serving);
            return Err(bad("authority is busy; predecessor remains active"));
        }
        _ => return Err(bad("authority did not seal")),
    }
    wait_equal(&edge.frozen, &edge.peers).await;
    edge.route.send_modify(|r| r.phase = Phase::Sealed);
    Ok(())
}
// The active file is also the irreversible decision record. A command retry after an
// uncertain ACTIVATE can only finish that target, even when its first reply was lost.
fn select(file: &Path, target: usize) -> io::Result<()> {
    use std::io::Write;
    let temp = file.with_extension("active.next");
    let mut work = std::fs::File::create(&temp)?;
    work.write_all(route_name(target).as_bytes())?;
    work.sync_all()?;
    std::fs::rename(temp, file)
}
fn sync_decision(file: &Path) -> io::Result<()> {
    std::fs::File::open(file.parent().ok_or(bad("missing state directory"))?)?.sync_all()
}

fn serving(edge: &Shared, target: usize) {
    edge.route.send_modify(|r| {
        r.active = target;
        r.origin = target;
        r.phase = Phase::Serving;
    });
}

async fn attach_all(edge: &Shared, target: usize, phase: Phase) -> io::Result<()> {
    let before = edge.route.borrow().clone();
    let next = Route {
        active: target,
        origin: before.origin,
        generation: before
            .generation
            .checked_add(1)
            .ok_or(bad("edge generation exhausted"))?,
        phase,
        attached: Arc::new(AtomicUsize::new(0)),
        attach_failed: Arc::new(AtomicBool::new(false)),
    };
    edge.route.send_replace(next.clone());
    while next.attached.load(Ordering::SeqCst) != edge.peers.load(Ordering::SeqCst) {
        if next.attach_failed.load(Ordering::SeqCst) {
            return Err(bad(
                "a held ticket failed to attach; activation was not issued",
            ));
        }
        sleep(Duration::from_millis(10)).await;
    }
    Ok(())
}

async fn activate(edge: &Shared, target: usize, file: &Path) -> io::Result<()> {
    sync_decision(file)?;
    let socket = &edge.slots[target].socket;
    match internal(socket, ToRuntime::Activate).await? {
        FromRuntime::Running => {}
        FromRuntime::Rejected(_)
            if matches!(
                internal(socket, ToRuntime::Status).await?,
                FromRuntime::RestorePending
            ) =>
        {
            // A private attachment may have closed between its ACK and the commit.
            // The durable destination remains the only permitted writer.
            attach_all(edge, target, Phase::Reattaching).await?;
            if !matches!(
                internal(socket, ToRuntime::Activate).await?,
                FromRuntime::Running
            ) {
                return Err(bad("destination is still awaiting its ticket set"));
            }
        }
        _ => return Err(bad("activation decision pending; retry the same target")),
    }
    serving(edge, target);
    Ok(())
}

async fn cold(edge: &Shared, target: usize, file: &Path) -> io::Result<()> {
    let r = edge.route.borrow().clone();
    if !matches!(r.phase, Phase::Sealed | Phase::Holding) || edge.peers.load(Ordering::SeqCst) != 0
    {
        return Err(bad("cold activation needs a sealed empty route"));
    }
    ready(edge, target).await?;
    if !matches!(
        internal(&edge.slots[target].socket, ToRuntime::Status).await?,
        FromRuntime::Running
    ) {
        return Err(bad("cold authority did not confirm its active fence"));
    }
    select(file, target)?;
    sync_decision(file)?;
    serving(edge, target);
    Ok(())
}

async fn restore(edge: &Shared, target: usize, abort: bool, file: &Path) -> io::Result<()> {
    let before = edge.route.borrow().clone();
    if before.phase == Phase::Serving {
        return if before.active == target {
            Ok(())
        } else {
            Err(bad("seal the active authority first"))
        };
    }
    if matches!(before.phase, Phase::Activating | Phase::Reattaching) {
        return if target == before.active {
            activate(edge, target, file).await
        } else {
            Err(bad("activation decision is already durable"))
        };
    }
    if !abort && (before.phase == Phase::Holding || before.origin == target) {
        return Err(bad("expected a sealed predecessor and a different target"));
    }
    let socket = &edge.slots[target].socket;
    match internal(socket, ToRuntime::Status).await? {
        FromRuntime::RestorePending => {}
        FromRuntime::Sealed if abort => {
            if !matches!(
                internal(socket, ToRuntime::Abort).await?,
                FromRuntime::Running
            ) {
                return Err(bad("predecessor refused recovery"));
            }
        }
        _ => return Err(bad("authority is not fenced for restoration")),
    }
    // Probe the database-backed service before the commit point. Every individual
    // resume is still read-only, and the authority verifies the full ticket set.
    ready(edge, target).await?;
    attach_all(edge, target, Phase::Restoring).await?;
    select(file, target)?;
    edge.route.send_modify(|r| r.phase = Phase::Activating);
    activate(edge, target, file).await
}
