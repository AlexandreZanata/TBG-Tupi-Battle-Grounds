//! Local loopback load ladder (`10 -> 25 -> 50 -> 100 -> 200` bots) across real WebSocket ->
//! Gateway -> UDS -> Worker -> PostgreSQL 19 (`BE25` F9). Strictly loopback-only (`127.0.0.0/8`).

use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use tbg_world_backend::accounts::AuthConfig;
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::cutover::{CutoverOptions, run_cutover};
use tbg_world_backend::ids::{SessionGeneration, Uuid128};
use tbg_world_backend::persistence::apply_backend_migrations;
use tbg_world_backend::pg_store::wallet::reconcile_sql;
use tbg_world_backend::protocol::{
    DOMAIN_PROTOCOL_VERSION, DomainCommand, DomainEnvelope, DomainReply, Secret, decode_reply,
    encode_envelope,
};
use tbg_world_backend::rolling_deploy::WorkerSlot;
use tbg_world_backend::runtime_wire::gateway::{GatewayConfig, start_gateway, worker_uds_path};
use tbg_world_backend::runtime_wire::worker::{WorkerConfig, start_worker};
use tbg_world_server::load_catalog;
use tbg_world_server::persistence::{Database, DatabaseConfig, DatabasePurpose};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

async fn connect_pg(dsn: &str) -> tokio_postgres::Client {
    let cfg: tokio_postgres::Config = dsn.parse().expect("parse PG dsn");
    let (client, conn) = cfg
        .connect(tokio_postgres::NoTls)
        .await
        .expect("connect PG");
    tokio::spawn(async move {
        let _ = conn.await;
    });
    client
}

async fn ws_connect_from_loopback_ip(
    target: SocketAddr,
    bot_index: usize,
) -> WebSocketStream<TcpStream> {
    let octet3 = u8::try_from(1 + (bot_index / 250)).unwrap_or(1);
    let octet4 = u8::try_from(1 + (bot_index % 250)).unwrap_or(1);
    let local_ip = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, octet3, octet4)), 0);
    let sock = TcpSocket::new_v4().expect("tcp v4 socket");
    sock.bind(local_ip).expect("bind distinct loopback ip");
    let stream = sock
        .connect(target)
        .await
        .expect("connect loopback gateway");
    let url = format!("ws://{target}/ws");
    let (ws, _) = client_async(&url, stream).await.expect("ws handshake");
    ws
}

async fn ws_rpc(
    ws: &mut WebSocketStream<TcpStream>,
    session_generation: SessionGeneration,
    command: DomainCommand,
) -> DomainReply {
    let env = DomainEnvelope {
        protocol_version: DOMAIN_PROTOCOL_VERSION,
        session_generation,
        operation_id: Uuid128::random_v4().expect("uuid"),
        command,
    };
    ws.send(Message::Binary(encode_envelope(&env).unwrap().into()))
        .await
        .expect("ws send");
    let frame = tokio::time::timeout(Duration::from_secs(30), ws.next())
        .await
        .expect("ws reply timeout")
        .expect("ws open")
        .expect("ws frame");
    match frame {
        Message::Binary(raw) => decode_reply(&raw).expect("decode reply"),
        other => panic!("expected binary reply, got {other:?}"),
    }
}

async fn http_get_text(addr: SocketAddr, path: &str) -> String {
    let mut s = TcpStream::connect(addr).await.expect("connect metrics");
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    out.split_once("\r\n\r\n")
        .map_or_else(String::new, |(_, b)| b.to_string())
}

fn metric_val(metrics: &str, name: &str) -> u64 {
    metrics
        .lines()
        .find(|l| l.starts_with(name))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

async fn run_one_bot(gateway_addr: SocketAddr, bot_index: usize) -> Result<u64, String> {
    let t0 = Instant::now();
    let mut ws = ws_connect_from_loopback_ip(gateway_addr, bot_index).await;
    let uname = format!("load_bot_{bot_index:03}");
    let pass = "LoadBotPass#2026!";

    let reg = ws_rpc(
        &mut ws,
        0,
        DomainCommand::RegisterAccount {
            username: uname.clone(),
            email: None,
            password: Secret(pass.into()),
        },
    )
    .await;
    if !reg.ok {
        return Err(format!("bot {bot_index} register failed: {reg:?}"));
    }

    let login = ws_rpc(
        &mut ws,
        0,
        DomainCommand::Login {
            username: uname,
            password: Secret(pass.into()),
        },
    )
    .await;
    if !login.ok {
        return Err(format!("bot {bot_index} login failed: {login:?}"));
    }
    let gen_id = serde_json::from_str::<serde_json::Value>(&login.payload_json)
        .unwrap()["session_generation"]
        .as_u64()
        .unwrap();

    let create = ws_rpc(
        &mut ws,
        gen_id,
        DomainCommand::CreateCharacter {
            display_name: format!("BotHero{bot_index:03}"),
        },
    )
    .await;
    if !create.ok {
        return Err(format!("bot {bot_index} create_char failed: {create:?}"));
    }

    let quest = ws_rpc(
        &mut ws,
        gen_id,
        DomainCommand::QuestAccept {
            quest_id: "ch01_q01_welcome".into(),
        },
    )
    .await;
    if !quest.ok {
        return Err(format!("bot {bot_index} quest_accept failed: {quest:?}"));
    }

    let party = ws_rpc(&mut ws, gen_id, DomainCommand::PartyCreate).await;
    if !party.ok {
        return Err(format!("bot {bot_index} party_create failed: {party:?}"));
    }

    Ok(t0.elapsed().as_millis() as u64)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn loopback_load_ladder_up_to_200_bots() {
    let migrator_dsn = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL")
        .expect("run via scripts/origins-db-fixture.sh (TBG_ORIGINS_TEST_MIGRATOR_URL unset)");
    let runtime_dsn = env::var("TBG_ORIGINS_TEST_RUNTIME_URL")
        .expect("run via scripts/origins-db-fixture.sh (TBG_ORIGINS_TEST_RUNTIME_URL unset)");

    let world_catalog = load_catalog(&repo_root().join("content")).unwrap();
    let db_cfg = DatabaseConfig::parse(&migrator_dsn, DatabasePurpose::Migrate).unwrap();
    Database::migrate(&db_cfg, &world_catalog).await.unwrap();

    let mut mig = connect_pg(&migrator_dsn).await;
    apply_backend_migrations(&mut mig).await.unwrap();
    let backend_dir = repo_root().join("content/backend");
    let backend_catalog = BackendCatalog::load_from_dir(&backend_dir).unwrap();
    run_cutover(
        &mut mig,
        &backend_catalog,
        &CutoverOptions {
            world_id: 1,
            apply: true,
            ..CutoverOptions::default()
        },
    )
    .await
    .unwrap();

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let uds_dir = env::temp_dir().join(format!("tbg-ladder-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&uds_dir).unwrap();

    let worker = start_worker(WorkerConfig {
        slot: WorkerSlot::A,
        uds_path: worker_uds_path(&uds_dir, WorkerSlot::A),
        admin_listen: "127.0.0.1:0".parse().unwrap(),
        content_dir: backend_dir,
        world_id: 1,
        db_dsn: runtime_dsn.clone(),
        auth_config: AuthConfig::fast_test(),
        admin_state_operators: Vec::new(),
    })
    .await
    .expect("start worker");

    let gateway = start_gateway(GatewayConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        metrics_listen: "127.0.0.1:0".parse().unwrap(),
        uds_dir: uds_dir.clone(),
        world_id: 1,
        db_dsn: runtime_dsn.clone(),
        default_region: "capital".into(),
    })
    .await
    .expect("start gateway");

    // Step ladder: 10 -> 25 -> 50 -> 100 -> 200 cumulative bots (5 commands each = 1,000 live E2E RPCs).
    let ladder = [10usize, 25, 50, 100, 200];
    let mut launched = 0usize;
    let mut total_errors = 0usize;

    for target in ladder {
        let wave_start = Instant::now();
        let mut handles = Vec::with_capacity(target - launched);
        for bot_id in launched..target {
            let addr = gateway.listen_addr;
            handles.push(tokio::spawn(async move { run_one_bot(addr, bot_id).await }));
        }
        let mut wave_latencies = Vec::with_capacity(handles.len());
        for h in handles {
            match h.await.expect("bot task join") {
                Ok(ms) => wave_latencies.push(ms),
                Err(err) => {
                    eprintln!("LOAD BOT ERROR: {err}");
                    total_errors += 1;
                }
            }
        }
        wave_latencies.sort_unstable();
        let p95_ms = wave_latencies
            .get((wave_latencies.len() * 95) / 100)
            .copied()
            .unwrap_or(0);
        let max_ms = wave_latencies.last().copied().unwrap_or(0);
        let metrics = http_get_text(worker.admin_addr, "/metrics").await;
        let ticks = metric_val(&metrics, "tbg_ticks_total ");
        let delayed = metric_val(&metrics, "tbg_delayed_ticks_total ");
        let tick_p99_us = metric_val(&metrics, "tbg_tick_duration_us_p99 ");
        let db_wait_p99_us = metric_val(&metrics, "tbg_db_pool_wait_us_p99 ");
        let argon2_p99_us = metric_val(&metrics, "tbg_argon2_queue_wait_us_p99 ");
        eprintln!(
            "LADDER rung={target:3} wave={} elapsed={}ms bot_flow_p95={}ms bot_flow_max={}ms ticks={} delayed_ticks={} tick_p99={}us db_pool_wait_p99={}us argon2_p99={}us errors={}",
            target - launched,
            wave_start.elapsed().as_millis(),
            p95_ms,
            max_ms,
            ticks,
            delayed,
            tick_p99_us,
            db_wait_p99_us,
            argon2_p99_us,
            total_errors
        );
        launched = target;
    }

    assert_eq!(
        total_errors, 0,
        "expected 0 bot errors across 200-bot ladder"
    );
    let final_metrics = http_get_text(worker.admin_addr, "/metrics").await;
    assert!(metric_val(&final_metrics, "tbg_ticks_total ") >= 5);
    assert_eq!(
        metric_val(&final_metrics, "tbg_delayed_ticks_total "),
        0,
        "20 Hz tick loop must have 0 delayed ticks during 200-bot Argon2+PG burst"
    );

    let rt_pg = connect_pg(&runtime_dsn).await;
    let char_count: i64 = rt_pg
        .query_one(
            "SELECT COUNT(*) FROM tbg_origins.account_characters WHERE world_id = 1",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(char_count, 200);

    let recon = reconcile_sql(&rt_pg, 1).await.expect("reconcile_sql");
    assert_eq!(recon.unbalanced_tx_count, 0);
    assert_eq!(recon.wallet_mismatch_count, 0);
    assert_eq!(recon.duplicate_live_instances, 0);

    gateway.shutdown().await;
    worker.shutdown().await;
    let _ = std::fs::remove_dir_all(&uds_dir);
}
