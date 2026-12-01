//! Gateway role (`--role gateway`): WebSocket edge, auth boundary, `GatewayRouter`, UDS worker forwarding, and control socket (`BE020`, `BE25` F5).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use axum::{
    Router,
    extract::{
        ConnectInfo, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use tokio::sync::{Mutex, watch};
use tokio::task::JoinSet;

use crate::error::{BackendError, BackendResult};
use crate::gateway::{GatewayRouter, UdsWorkerFrame};
use crate::ids::{AccountId, CharacterId, SessionGeneration};
use crate::pg_store::{PgBackendStore, PgPoolConfig};
use crate::protocol::{
    DOMAIN_PROTOCOL_VERSION, DomainCommand, DomainReply, MAX_DOMAIN_FRAME_BYTES, decode_envelope,
    encode_reply,
};
use crate::rolling_deploy::WorkerSlot;

use super::{
    ControlAck, GatewayControlCmd, WorkerDomainReply, WorkerUdsReply, WorkerUdsRequest,
    bind_loopback_tcp, bind_restricted_uds, now_unix_ms, read_uds_packet, uds_rpc,
    write_uds_packet,
};

/// Startup configuration for `--role gateway` (`BE24` §6.1, Decision 7 & 8).
#[derive(Clone, Debug)]
pub struct GatewayConfig {
    pub listen: SocketAddr,
    pub metrics_listen: SocketAddr,
    pub uds_dir: PathBuf,
    pub world_id: u64,
    pub db_dsn: String,
    pub default_region: String,
}

#[derive(Clone)]
struct GatewayAppState {
    router: Arc<Mutex<GatewayRouter>>,
    uds_dir: Arc<PathBuf>,
    default_region: String,
    ready: Arc<AtomicBool>,
    ws_connections: Arc<AtomicU64>,
    frames_forwarded: Arc<AtomicU64>,
}

/// Running gateway handle exposing actual bound listeners and graceful shutdown.
pub struct RunningGateway {
    pub listen_addr: SocketAddr,
    pub metrics_addr: SocketAddr,
    pub control_uds: PathBuf,
    shutdown: watch::Sender<bool>,
    tasks: JoinSet<()>,
}

impl RunningGateway {
    pub async fn shutdown(mut self) {
        let _ = self.shutdown.send(true);
        while self.tasks.join_next().await.is_some() {}
        let _ = std::fs::remove_file(&self.control_uds);
    }
}

/// Starts the independent Gateway process (holds ZERO game-outcome authority).
pub async fn start_gateway(config: GatewayConfig) -> BackendResult<RunningGateway> {
    let store = PgBackendStore::connect(PgPoolConfig::new(&config.db_dsn, config.world_id)).await?;

    // Seed GatewayRouter from PostgreSQL region_ownership rows so routing matches active workers.
    let mut gw_router = GatewayRouter::new();
    {
        let conn = store.acquire().await?;
        let rows = conn
            .client()
            .query(
                "SELECT region_content_id, owner_worker_id, owner_generation
                 FROM tbg_origins.region_ownership
                 WHERE world_id = $1",
                &[&(config.world_id as i64)],
            )
            .await
            .map_err(|e| crate::pg_store::map_pg_err("load gateway routes", e))?;
        for row in rows {
            let rid: String = row.get(0);
            let worker_id: String = row.get(1);
            let gen_i64: i64 = row.get(2);
            let slot = if worker_id.ends_with('b') {
                WorkerSlot::B
            } else {
                WorkerSlot::A
            };
            let _ = gw_router.update_route(
                rid,
                slot,
                u64::try_from(gen_i64.max(1)).unwrap_or(1),
                false,
            );
        }
    }

    let game_listener = tokio::net::TcpListener::bind(config.listen)
        .await
        .map_err(|e| BackendError::InvalidState(format!("bind gateway {}: {e}", config.listen)))?;
    let listen_addr = game_listener
        .local_addr()
        .map_err(|e| BackendError::InvalidState(format!("gateway local_addr: {e}")))?;

    // Metrics/health listener is strictly loopback-only (`BE24` §5.1).
    let metrics_listener = bind_loopback_tcp(config.metrics_listen).await?;
    let metrics_addr = metrics_listener
        .local_addr()
        .map_err(|e| BackendError::InvalidState(format!("gateway metrics local_addr: {e}")))?;

    let control_uds = config.uds_dir.join("gateway-control.sock");
    let control_listener = bind_restricted_uds(&control_uds)?;

    let state = GatewayAppState {
        router: Arc::new(Mutex::new(gw_router)),
        uds_dir: Arc::new(config.uds_dir),
        default_region: config.default_region,
        ready: Arc::new(AtomicBool::new(true)),
        ws_connections: Arc::new(AtomicU64::new(0)),
        frames_forwarded: Arc::new(AtomicU64::new(0)),
    };

    let game_app = Router::new()
        .route("/ws", get(ws_upgrade))
        .with_state(state.clone());
    let ops_app = Router::new()
        .route("/health/live", get(gw_live))
        .route("/health/ready", get(gw_ready))
        .route("/metrics", get(gw_metrics))
        .with_state(state.clone());

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut tasks = JoinSet::new();

    // 1. Public WebSocket listener (`127.0.0.1:8797` behind Caddy TLS).
    {
        let mut stop = shutdown_rx.clone();
        tasks.spawn(async move {
            let _ = axum::serve(
                game_listener,
                game_app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(async move {
                let _ = stop.wait_for(|v| *v).await;
            })
            .await;
        });
    }

    // 2. Loopback metrics/health listener (`127.0.0.1:8789`).
    {
        let mut stop = shutdown_rx.clone();
        tasks.spawn(async move {
            let _ = axum::serve(metrics_listener, ops_app)
                .with_graceful_shutdown(async move {
                    let _ = stop.wait_for(|v| *v).await;
                })
                .await;
        });
    }

    // 3. Local control UDS (`gateway-control.sock`) for rolling-deploy route switches.
    {
        let mut stop = shutdown_rx.clone();
        let st = state.clone();
        tasks.spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    _ = stop.wait_for(|v| *v) => break,
                    accepted = control_listener.accept() => {
                        let Ok((mut stream, _)) = accepted else { continue; };
                        let st_conn = st.clone();
                        tokio::spawn(async move {
                            while let Ok(cmd) = read_uds_packet::<GatewayControlCmd>(&mut stream).await {
                                let ack = handle_gateway_control(&st_conn, cmd).await;
                                if write_uds_packet(&mut stream, &ack).await.is_err() {
                                    break;
                                }
                            }
                        });
                    }
                }
            }
        });
    }

    Ok(RunningGateway {
        listen_addr,
        metrics_addr,
        control_uds,
        shutdown: shutdown_tx,
        tasks,
    })
}

async fn handle_gateway_control(state: &GatewayAppState, cmd: GatewayControlCmd) -> ControlAck {
    match cmd {
        GatewayControlCmd::UpdateRoute {
            region_id,
            slot,
            owner_generation,
            handoff_buffering,
        } => {
            let released = {
                let mut guard = state.router.lock().await;
                guard.update_route(&region_id, slot, owner_generation, handoff_buffering)
            };
            match released {
                Ok(buffered) => {
                    // Forward buffered frames relabeled to the new owner generation in arrival order!
                    for (target_slot, frame) in buffered {
                        let sock = worker_uds_path(&state.uds_dir, target_slot);
                        let _ = uds_rpc::<WorkerUdsRequest, WorkerUdsReply>(
                            &sock,
                            &WorkerUdsRequest::Domain {
                                frame,
                                access_token: None,
                                active_character_id: None,
                                client_ip: "handoff_flush".to_string(),
                            },
                        )
                        .await;
                    }
                    let mut ack = ControlAck::ok("route updated");
                    ack.slot = Some(slot);
                    ack.owner_generation = Some(owner_generation);
                    ack
                }
                Err(e) => ControlAck::err(format!("route update refused: {e}")),
            }
        }
        GatewayControlCmd::GetRoute { region_id } => {
            let guard = state.router.lock().await;
            match guard.route(&region_id) {
                Some(r) => {
                    let mut ack = ControlAck::ok("route found");
                    ack.slot = Some(r.slot);
                    ack.owner_generation = Some(r.owner_generation);
                    ack
                }
                None => ControlAck::err("route not found"),
            }
        }
    }
}

async fn gw_live() -> (StatusCode, &'static str) {
    (StatusCode::OK, "{\"live\":true}\n")
}

async fn gw_ready(State(state): State<GatewayAppState>) -> (StatusCode, &'static str) {
    if state.ready.load(Ordering::Acquire) {
        (StatusCode::OK, "{\"ready\":true}\n")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "{\"ready\":false}\n")
    }
}

async fn gw_metrics(State(state): State<GatewayAppState>) -> String {
    let fencing = state.router.lock().await.fencing_rejections_total();
    format!(
        "# TYPE tbg_gateway_active_ws gauge\ntbg_gateway_active_ws {}\n\
         # TYPE tbg_gateway_frames_forwarded_total counter\ntbg_gateway_frames_forwarded_total {}\n\
         # TYPE tbg_gateway_fencing_rejections_total counter\ntbg_gateway_fencing_rejections_total {}\n",
        state.ws_connections.load(Ordering::Relaxed),
        state.frames_forwarded.load(Ordering::Relaxed),
        fencing
    )
}

async fn ws_upgrade(
    ws: WebSocketUpgrade,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    State(state): State<GatewayAppState>,
) -> impl IntoResponse {
    ws.max_frame_size(MAX_DOMAIN_FRAME_BYTES)
        .max_message_size(MAX_DOMAIN_FRAME_BYTES)
        .on_upgrade(move |socket| handle_ws_session(socket, peer, state))
}

struct WsConnectionIdentity {
    account_id: Option<AccountId>,
    session_generation: SessionGeneration,
    access_token: Option<String>,
    active_character_id: Option<CharacterId>,
    region_id: String,
}

fn is_public_auth_command(cmd: &DomainCommand) -> bool {
    matches!(
        cmd,
        DomainCommand::RegisterAccount { .. }
            | DomainCommand::Login { .. }
            | DomainCommand::RefreshSession { .. }
            | DomainCommand::StartPasswordRecovery { .. }
            | DomainCommand::CompletePasswordRecovery { .. }
    )
}

async fn handle_ws_session(mut socket: WebSocket, peer: SocketAddr, state: GatewayAppState) {
    state.ws_connections.fetch_add(1, Ordering::Relaxed);
    let client_ip = peer.ip().to_string();
    let mut id = WsConnectionIdentity {
        account_id: None,
        session_generation: 0,
        access_token: None,
        active_character_id: None,
        region_id: state.default_region.clone(),
    };

    while let Some(Ok(msg)) = socket.recv().await {
        let Message::Binary(bytes) = msg else {
            if matches!(msg, Message::Close(_)) {
                break;
            }
            continue;
        };

        let envelope = match decode_envelope(&bytes) {
            Ok(env) => env,
            Err(err) => {
                let _ = send_ws_reply(
                    &mut socket,
                    &DomainReply::from_error(Default::default(), &err),
                )
                .await;
                continue;
            }
        };

        // Auth boundary (`BE24` §2.1): unauthenticated sockets may ONLY send public auth commands.
        if id.account_id.is_none() && !is_public_auth_command(&envelope.command) {
            let err = BackendError::Unauthorized("authentication required".into());
            let _ = send_ws_reply(
                &mut socket,
                &DomainReply::from_error(envelope.operation_id, &err),
            )
            .await;
            continue;
        }
        if id.account_id.is_some()
            && !is_public_auth_command(&envelope.command)
            && envelope.session_generation != id.session_generation
        {
            let err = BackendError::SessionSuperseded {
                expected: id.session_generation,
                provided: envelope.session_generation,
            };
            let _ = send_ws_reply(
                &mut socket,
                &DomainReply::from_error(envelope.operation_id, &err),
            )
            .await;
            break;
        }

        let routed = {
            let mut guard = state.router.lock().await;
            guard.route_client_frame(
                &client_ip,
                DOMAIN_PROTOCOL_VERSION,
                &id.region_id,
                id.account_id.unwrap_or(0),
                id.session_generation,
                bytes.to_vec(),
                now_unix_ms(),
            )
        };
        let (slot, uds_frame): (WorkerSlot, UdsWorkerFrame) = match routed {
            Ok(Some(pair)) => pair,
            Ok(None) => {
                // Buffered during brief handoff; reply retry hint.
                let err = BackendError::StaleOwnerGeneration {
                    expected: 0,
                    provided: 0,
                };
                let _ = send_ws_reply(
                    &mut socket,
                    &DomainReply::from_error(envelope.operation_id, &err),
                )
                .await;
                continue;
            }
            Err(err) => {
                let _ = send_ws_reply(
                    &mut socket,
                    &DomainReply::from_error(envelope.operation_id, &err),
                )
                .await;
                continue;
            }
        };

        let sock_path = worker_uds_path(&state.uds_dir, slot);
        let uds_resp = uds_rpc::<WorkerUdsRequest, WorkerUdsReply>(
            &sock_path,
            &WorkerUdsRequest::Domain {
                frame: uds_frame,
                access_token: id.access_token.clone(),
                active_character_id: id.active_character_id,
                client_ip: client_ip.clone(),
            },
        )
        .await;

        let worker_reply: WorkerDomainReply = match uds_resp {
            Ok(WorkerUdsReply::Domain(r)) => r,
            Ok(_) => {
                let err = BackendError::Protocol("unexpected worker reply type".into());
                let _ = send_ws_reply(
                    &mut socket,
                    &DomainReply::from_error(envelope.operation_id, &err),
                )
                .await;
                continue;
            }
            Err(err) => {
                let _ = send_ws_reply(
                    &mut socket,
                    &DomainReply::from_error(envelope.operation_id, &err),
                )
                .await;
                continue;
            }
        };

        // Fence stale worker replies against Gateway's active owner_generation (`BE020`).
        let accepted = {
            let guard = state.router.lock().await;
            guard.accept_worker_reply(
                &worker_reply.region_id,
                worker_reply.worker_slot,
                worker_reply.owner_generation,
            )
        };
        if let Err(err) = accepted {
            let _ = send_ws_reply(
                &mut socket,
                &DomainReply::from_error(envelope.operation_id, &err),
            )
            .await;
            continue;
        }

        state.frames_forwarded.fetch_add(1, Ordering::Relaxed);
        if let Some(acc) = worker_reply.bound_account_id {
            id.account_id = Some(acc);
        }
        if let Some(gen_id) = worker_reply.bound_session_generation {
            id.session_generation = gen_id;
        }
        if let Some(tok) = worker_reply.bound_access_token {
            id.access_token = Some(tok);
        }
        if let Some(cid) = worker_reply.bound_character_id {
            id.active_character_id = Some(cid);
        }
        if let Some(rid) = worker_reply.bound_region_id {
            id.region_id = rid;
        }

        if send_ws_reply(&mut socket, &worker_reply.reply)
            .await
            .is_err()
        {
            break;
        }
        if worker_reply.supersede_disconnect {
            break;
        }
    }

    state.ws_connections.fetch_sub(1, Ordering::Relaxed);
}

async fn send_ws_reply(socket: &mut WebSocket, reply: &DomainReply) -> BackendResult<()> {
    let raw = encode_reply(reply)?;
    socket
        .send(Message::Binary(raw.into()))
        .await
        .map_err(|e| BackendError::Protocol(format!("ws send reply: {e}")))
}

pub fn worker_uds_path(uds_dir: &Path, slot: WorkerSlot) -> PathBuf {
    let suffix = match slot {
        WorkerSlot::A => "a",
        WorkerSlot::B => "b",
    };
    uds_dir.join(format!("worker-{suffix}.sock"))
}
