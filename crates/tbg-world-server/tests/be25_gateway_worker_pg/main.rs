//! End-to-end PostgreSQL + UDS + WebSocket tests for Gateway, Workers, fencing, and rolling deploy (`BE25` F5).

mod rolling_handoff_and_recovery;
mod ws_session_and_commands;

use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::cutover::{CutoverOptions, run_cutover};
use tbg_world_backend::ids::{OperationId, SessionGeneration, Uuid128};
use tbg_world_backend::persistence::apply_backend_migrations;
use tbg_world_backend::protocol::{
    DOMAIN_PROTOCOL_VERSION, DomainCommand, DomainEnvelope, DomainReply, decode_reply,
    encode_envelope,
};
use tbg_world_server::load_catalog;
use tbg_world_server::persistence::{Database, DatabaseConfig, DatabasePurpose};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

pub type WsClient = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn content_backend_dir() -> PathBuf {
    repo_root().join("content/backend")
}

pub fn unique_uds_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = env::temp_dir().join(format!("tbg-be25-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp uds dir");
    dir
}

pub async fn connect_pg(dsn: &str) -> tokio_postgres::Client {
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

/// Installs migrations 1..3 + 1004..1006, runs idempotent cutover (seeding region_ownership for Slot A),
/// and returns `(migrator_dsn, runtime_dsn)`. Requires `scripts/origins-db-fixture.sh`.
pub async fn prepare_fixture_db() -> (String, String) {
    let migrator_dsn = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL")
        .expect("run via scripts/origins-db-fixture.sh (TBG_ORIGINS_TEST_MIGRATOR_URL unset)");
    let runtime_dsn = env::var("TBG_ORIGINS_TEST_RUNTIME_URL")
        .expect("run via scripts/origins-db-fixture.sh (TBG_ORIGINS_TEST_RUNTIME_URL unset)");

    let world_catalog = load_catalog(&repo_root().join("content")).expect("load world catalog");
    let db_cfg = DatabaseConfig::parse(&migrator_dsn, DatabasePurpose::Migrate).expect("db cfg");
    Database::migrate(&db_cfg, &world_catalog)
        .await
        .expect("apply server migrations 1..3");

    let mut client = connect_pg(&migrator_dsn).await;
    apply_backend_migrations(&mut client)
        .await
        .expect("apply backend migrations 1004..1006");

    // Reset ownership, checkpoints, & deployment journal so sequential tests start cleanly at Slot A gen 1.
    client
        .batch_execute(
            "DELETE FROM tbg_origins.deployment_journal;
             DELETE FROM tbg_origins.world_checkpoints WHERE world_id = 1;
             DELETE FROM tbg_origins.region_ownership WHERE world_id = 1;",
        )
        .await
        .expect("reset region_ownership for test");

    let backend_catalog =
        BackendCatalog::load_from_dir(&content_backend_dir()).expect("load backend catalog");
    let opts = CutoverOptions {
        world_id: 1,
        apply: true,
        ..CutoverOptions::default()
    };
    run_cutover(&mut client, &backend_catalog, &opts)
        .await
        .expect("seed cutover + region_ownership");

    (migrator_dsn, runtime_dsn)
}

pub async fn ws_connect(addr: SocketAddr) -> WsClient {
    let url = format!("ws://{addr}/ws");
    let (stream, _) = connect_async(&url).await.expect("ws connect");
    stream
}

pub async fn ws_rpc(
    ws: &mut WsClient,
    session_generation: SessionGeneration,
    command: DomainCommand,
) -> DomainReply {
    let op_id: OperationId = Uuid128::random_v4().expect("uuid");
    let env = DomainEnvelope {
        protocol_version: DOMAIN_PROTOCOL_VERSION,
        session_generation,
        operation_id: op_id,
        command,
    };
    let bytes = encode_envelope(&env).expect("encode envelope");
    ws.send(Message::Binary(bytes.into()))
        .await
        .expect("ws send");
    let frame = tokio::time::timeout(Duration::from_secs(10), ws.next())
        .await
        .expect("ws reply timeout")
        .expect("ws stream open")
        .expect("ws frame ok");
    match frame {
        Message::Binary(raw) => decode_reply(&raw).expect("decode domain reply"),
        other => panic!("expected binary DomainReply, got {other:?}"),
    }
}

pub async fn http_get(addr: SocketAddr, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.expect("connect loopback");
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.expect("write http");
    let mut resp = String::new();
    stream.read_to_string(&mut resp).await.expect("read http");
    let status = resp
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let body = resp
        .split_once("\r\n\r\n")
        .map_or_else(String::new, |(_, b)| b.to_string());
    (status, body)
}
