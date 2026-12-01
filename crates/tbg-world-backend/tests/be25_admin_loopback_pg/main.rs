//! End-to-end PostgreSQL + loopback HTTP tests for Admin RBAC, token file permissions,
//! append-only audit logs, live `/health/ready`, and migrator content publish/rollback (`BE25` F6).

mod content_and_readiness;
mod security_and_rbac;

use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::cutover::{CutoverOptions, run_cutover};
use tbg_world_backend::persistence::apply_backend_migrations;
use tbg_world_server::load_catalog;
use tbg_world_server::persistence::{Database, DatabaseConfig, DatabasePurpose};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn content_backend_dir() -> PathBuf {
    repo_root().join("content/backend")
}

pub fn assets_registry_path() -> PathBuf {
    repo_root().join("assets/registry.json")
}

pub fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = env::temp_dir().join(format!("tbg-f6-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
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

    let backend_catalog =
        BackendCatalog::load_from_dir(&content_backend_dir()).expect("load backend catalog");
    let opts = CutoverOptions {
        world_id: 1,
        apply: true,
        ..CutoverOptions::default()
    };
    run_cutover(&mut client, &backend_catalog, &opts)
        .await
        .expect("seed cutover");

    (migrator_dsn, runtime_dsn)
}

pub async fn http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&str>,
) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.expect("connect loopback");
    let payload = body.unwrap_or("");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Length: {}\r\n",
        payload.len()
    );
    if body.is_some() {
        req.push_str("Content-Type: application/json\r\n");
    }
    if let Some(tok) = token {
        req.push_str(&format!("x-tbg-admin-token: {tok}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(payload);
    stream.write_all(req.as_bytes()).await.expect("write http");
    let mut resp = String::new();
    stream.read_to_string(&mut resp).await.expect("read http");
    let status = resp
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let resp_body = resp
        .split_once("\r\n\r\n")
        .map_or_else(String::new, |(_, b)| b.to_string());
    (status, resp_body)
}
