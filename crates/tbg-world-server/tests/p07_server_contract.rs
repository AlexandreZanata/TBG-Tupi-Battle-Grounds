//! Real localhost WebSocket and isolated PostgreSQL checks for the P07 slice.

use std::{
    env, fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use tbg_world_core::content::Catalog;
use tbg_world_protocol::{
    ClientMsg, EntityRow, Hello, Intent, IntentKind, ProtocolErrorCode, RegionBegin, ResultCode,
    Resync, ServerMsg, Snapshot, Welcome, decode_server, encode_client,
};
use tbg_world_server::{
    ServerConfig, ServerError, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
    start,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_postgres::{Client, NoTls};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{
        Error, Message,
        client::IntoClientRequest,
        protocol::frame::{
            Frame,
            coding::{Data, OpCode},
        },
    },
};

const DEADLINE: Duration = Duration::from_secs(4);
const ORIGIN: &str = "http://127.0.0.1:8789";
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[test]
fn c010_c015_c023_guard_local_startup_before_io() {
    let local = "127.0.0.1:0".parse().unwrap();
    assert!(ServerConfig::new("0.0.0.0:0".parse().unwrap(), local, true, None).is_err());
    assert!(ServerConfig::new(local, "0.0.0.0:0".parse().unwrap(), false, None).is_err());
    for origin in ["null", "*", "http://127.0.0.1", "http://127.0.0.1:8789/"] {
        assert!(ServerConfig::new(local, local, true, Some(origin.into())).is_err());
    }
    for dsn in [
        "",
        "postgresql://tbg_origins_runtime@192.0.2.1/tbg_origins_test",
        "postgresql://tbg_origins_runtime@localhost/tbg_origins_test",
        "postgresql://tbg_origins_runtime@127.0.0.1/tbg_origins",
        "postgresql://tbg_origins_runtime@127.0.0.1/tbg_classic",
        "postgresql://tbg_origins_migrator@127.0.0.1/tbg_origins_test",
        "postgresql://tbg_origins_runtime@127.0.0.1/tbg_origins_test?options=x",
    ] {
        assert!(DatabaseConfig::parse_test(dsn, DatabasePurpose::Runtime).is_err());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c007_c008_c010_c015_c018_real_admission_movement_and_checkpoints() {
    let migrator_url = test_url("TBG_ORIGINS_TEST_MIGRATOR_URL");
    let runtime_url = test_url("TBG_ORIGINS_TEST_RUNTIME_URL");
    // Both guarded test URLs are checked before even the first real connection.
    let migration = test_config(&migrator_url, DatabasePurpose::Migrate);
    let runtime = test_config(&runtime_url, DatabasePurpose::Runtime);
    let catalog = fixture_catalog();
    Database::migrate(&migration, &catalog).await.unwrap();
    Database::migrate(&migration, &catalog).await.unwrap();
    let sql = test_sql(&migrator_url, DatabasePurpose::Migrate).await;
    let history = sql
        .query_one(
            "SELECT array_agg(version ORDER BY version) FROM tbg_origins.schema_migrations",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(history.get::<_, Vec<i32>>(0), (1..=11).collect::<Vec<_>>());

    let token = issue_with_cli(&runtime_url);
    let repository = Database::open(&runtime, &catalog).await.unwrap();
    let original = repository.authenticate(&token).await.unwrap().character;
    let revoked = new_token();
    repository
        .issue_credential(&revoked, Duration::from_secs(60))
        .await
        .unwrap();
    repository.revoke_credential(&revoked).await.unwrap();
    let expired = new_token();
    repository
        .issue_credential(&expired, Duration::from_secs(1))
        .await
        .unwrap();

    let disabled = start(config(false), &runtime, fixture_catalog())
        .await
        .unwrap();
    assert_upgrade_status(disabled.gameplay_addr, None, 404).await;
    assert!(disabled.shutdown().await.unwrap().clean);

    let server = start(config(true), &runtime, fixture_catalog())
        .await
        .unwrap();
    let address = server.gameplay_addr;
    assert!(Database::open_authority(&runtime, &catalog).await.is_err());
    assert!(
        get_http(address, "/metrics")
            .await
            .starts_with("HTTP/1.1 404")
    );
    assert!(
        get_http(server.operations_addr, "/health")
            .await
            .ends_with("ready\n")
    );
    assert_upgrade_status(address, Some("http://127.0.0.1:8790"), 403).await;
    assert_upgrade_status(address, Some("null"), 403).await;
    let digest = catalog.digest();
    reject_hello(
        address,
        &hello(digest, new_token()),
        ProtocolErrorCode::AdmissionDenied,
    )
    .await;
    reject_hello(
        address,
        &hello(digest, revoked),
        ProtocolErrorCode::AdmissionDenied,
    )
    .await;
    tokio::time::sleep(Duration::from_millis(1050)).await;
    reject_hello(
        address,
        &hello(digest, expired),
        ProtocolErrorCode::AdmissionDenied,
    )
    .await;
    reject_hello(
        address,
        &hello([0; 32], token),
        ProtocolErrorCode::CatalogMismatch,
    )
    .await;
    let mut unsupported = hello(digest, token);
    unsupported[4] += 1;
    reject_hello(address, &unsupported, ProtocolErrorCode::UnsupportedVersion).await;
    reject_hello(address, &[1, 2, 3], ProtocolErrorCode::Malformed).await;
    reject_oversized(address).await;
    reject_oversized_aggregate(address).await;

    let (mut old, first) = enter(address, Some(ORIGIN), digest, token).await;
    let (mut current, next) = enter(address, None, digest, token).await;
    assert_eq!(next.welcome.world_id, first.welcome.world_id);
    assert_eq!(next.welcome.character_id, first.welcome.character_id);
    assert!(next.welcome.session_generation > first.welcome.session_generation);
    assert_eq!(next.begin.self_entity_id, first.begin.self_entity_id);
    // A late packet or stale close must leave the new lease usable and neutral.
    let _ = old
        .send(Message::Binary(
            encode_client(&movement(first.begin, 1, -1)).unwrap().into(),
        ))
        .await;
    let _ = old.close(None).await;
    assert_eq!(
        self_row(&next.snapshot, next.begin).x_cm,
        original.position.x_cm
    );
    let final_row = move_and_stop(&mut current, next.begin, next.snapshot).await;
    check_resync(&mut current, next.begin, final_row).await;
    let metrics = get_http(server.operations_addr, "/metrics").await;
    assert!(metrics.contains("tbg_origins_ticks_total "));
    assert!(metrics.contains("tbg_origins_snapshots_sent_total "));
    assert!(metrics.contains("tbg_origins_db_available 1"));
    let drained = server.shutdown().await.unwrap();
    assert!(
        drained.clean,
        "confirmed checkpoint was not drained: {drained:?}"
    );
    assert_eq!(drained.unconfirmed_checkpoints, Some(0));
    let saved = repository.authenticate(&token).await.unwrap().character;
    assert_eq!(saved.character, original.character);
    assert!(saved.revision > original.revision);
    assert_eq!(saved.position.x_cm, final_row.x_cm);
    assert_eq!(saved.position.z_cm, final_row.z_cm);

    let restarted = start(config(true), &runtime, fixture_catalog())
        .await
        .unwrap();
    let (mut socket, reconnect) = enter(restarted.gameplay_addr, None, digest, token).await;
    assert_eq!(reconnect.welcome.character_id, saved.character.get());
    let start_row = self_row(&reconnect.snapshot, reconnect.begin);
    assert_eq!(
        (start_row.x_cm, start_row.z_cm),
        (saved.position.x_cm, saved.position.z_cm)
    );
    let second_row = move_and_stop(&mut socket, reconnect.begin, reconnect.snapshot).await;
    assert!(second_row.x_cm > saved.position.x_cm);

    // Force a genuine PostgreSQL UPDATE rejection on the disposable database.
    sql.batch_execute(
        "REVOKE UPDATE (x_cm) ON tbg_origins.character_locations FROM tbg_origins_runtime",
    )
    .await
    .unwrap();
    let failed = restarted.shutdown().await;
    sql.batch_execute(
        "GRANT UPDATE (x_cm) ON tbg_origins.character_locations TO tbg_origins_runtime",
    )
    .await
    .unwrap();
    let failed = failed.unwrap();
    assert!(!failed.clean);
    assert!(
        failed
            .unconfirmed_checkpoints
            .is_some_and(|count| count > 0)
    );
    let unchanged = repository.authenticate(&token).await.unwrap().character;
    assert_eq!(unchanged.revision, saved.revision);
    assert_eq!(unchanged.position, saved.position);

    let losing_authority = start(config(true), &runtime, fixture_catalog())
        .await
        .unwrap();
    let (mut abandoned, _) = enter(losing_authority.gameplay_addr, None, digest, token).await;
    let runtime_sql = test_sql(&runtime_url, DatabasePurpose::Runtime).await;
    // C018-I01: remove the exact current writer on this disposable database.
    let terminated = runtime_sql
        .query_one(
            "SELECT pg_terminate_backend(pid)
             FROM pg_locks
             WHERE locktype = 'advisory'
               AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
               AND classid = 1413629775::oid AND objid = 1380013396::oid AND objsubid = 1
               AND mode = 'ExclusiveLock' AND granted",
            &[],
        )
        .await
        .unwrap();
    assert!(terminated.get::<_, bool>(0));
    let outcome = timeout(DEADLINE, losing_authority.run_until(std::future::pending()))
        .await
        .expect("database authority loss cutoff");
    assert_eq!(outcome, Err(ServerError::AuthorityLost));
    expect_socket_closes(&mut abandoned).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c024_i01_i03_i04_private_metrics_record_timeout_while_world_progresses() {
    let migration_url = test_url("TBG_ORIGINS_TEST_MIGRATOR_URL");
    let runtime_url = test_url("TBG_ORIGINS_TEST_RUNTIME_URL");
    let migration = test_config(&migration_url, DatabasePurpose::Migrate);
    let runtime = test_config(&runtime_url, DatabasePurpose::Runtime);
    let catalog = fixture_catalog();
    Database::migrate(&migration, &catalog).await.unwrap();
    let token = issue_with_cli(&runtime_url);
    let digest = catalog.digest();
    let server = start(config(true), &runtime, catalog).await.unwrap();
    let sql = test_sql(&migration_url, DatabasePurpose::Migrate).await;
    let before = get_http(server.operations_addr, "/metrics").await;
    sql.batch_execute("BEGIN; LOCK tbg_origins.dev_credentials IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    reject_hello(
        server.gameplay_addr,
        &hello(digest, token),
        ProtocolErrorCode::Unavailable,
    )
    .await;
    sql.batch_execute("ROLLBACK").await.unwrap();

    let after = get_http(server.operations_addr, "/metrics").await;
    for family in ["world", "capital", "outer_forest"] {
        let step = format!("tbg_origins_{family}_step_samples_total");
        let lag = format!("tbg_origins_{family}_lag_samples_total");
        let samples = metric_value(&after, &step);
        assert!(samples > metric_value(&before, &step) + 10);
        assert_eq!(metric_value(&after, &lag), samples);
        assert_eq!(
            metric_value(
                &after,
                &format!("tbg_origins_{family}_step_micros_bucket_inf_total")
            ),
            samples
        );
    }
    for metric in [
        "tbg_origins_db_authenticate_wait_samples_total",
        "tbg_origins_db_authenticate_run_samples_total",
        "tbg_origins_db_authenticate_unavailable_total",
    ] {
        assert_eq!(metric_value(&after, metric), 1);
    }
    assert_eq!(
        metric_value(&after, "tbg_origins_db_authenticate_expired_total"),
        0
    );
    // PostgreSQL's 1 s lock timeout expires before the worker deadline.
    assert!(metric_value(&after, "tbg_origins_db_authenticate_run_micros_total") >= 500_000);
    assert_eq!(
        metric_value(&after, "tbg_origins_db_authenticate_deadline_total"),
        0
    );
    let secret = token
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert!(!after.contains(&secret));
    let (_client, connected) = enter(server.gameplay_addr, None, digest, token).await;
    assert_eq!(
        connected.snapshot.region_epoch,
        connected.begin.region_epoch
    );
    assert!(server.shutdown().await.unwrap().clean);
}

fn metric_value(response: &str, name: &str) -> u64 {
    response
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find_map(|(key, value)| (key == name).then(|| value.parse().unwrap()))
        .unwrap_or_else(|| panic!("missing metric {name}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c015_i03_c018_conflicting_checkpoint_retires_and_recovers_the_resident() {
    let migrator_url = test_url("TBG_ORIGINS_TEST_MIGRATOR_URL");
    let runtime_url = test_url("TBG_ORIGINS_TEST_RUNTIME_URL");
    let migration = test_config(&migrator_url, DatabasePurpose::Migrate);
    let runtime = test_config(&runtime_url, DatabasePurpose::Runtime);
    let catalog = fixture_catalog();
    Database::migrate(&migration, &catalog).await.unwrap();
    let sql = test_sql(&migrator_url, DatabasePurpose::Migrate).await;
    let token = issue_with_cli(&runtime_url);

    let server = start(config(true), &runtime, catalog).await.unwrap();
    let digest = fixture_catalog().digest();
    let (mut live, first) = enter(server.gameplay_addr, None, digest, token).await;
    let character = i64::try_from(first.welcome.character_id).unwrap();
    let changed = sql
        .execute(
            "UPDATE tbg_origins.character_locations
         SET x_cm = -300, character_revision = character_revision + 1
         WHERE world_id = 1 AND character_id = $1 AND character_revision = 1",
            &[&character],
        )
        .await
        .unwrap();
    assert_eq!(changed, 1);
    assert!(
        move_and_stop(&mut live, first.begin, first.snapshot)
            .await
            .x_cm
            > 0
    );

    let code = timeout(Duration::from_secs(10), async {
        while let Some(result) = live.next().await {
            if let Ok(Message::Close(frame)) = result {
                return frame.map(|frame| u16::from(frame.code));
            }
        }
        None
    })
    .await
    .expect("checkpoint conflict must retire the old lease");
    assert_eq!(code, Some(4003));
    timeout(DEADLINE, async {
        loop {
            let report = get_http(server.operations_addr, "/metrics").await;
            if report.contains("tbg_origins_checkpoint_recoveries_total 1") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("same-writer durable read should clear the fence");

    let (_reconnected, next) = enter(server.gameplay_addr, None, digest, token).await;
    assert_eq!(next.welcome.character_id, first.welcome.character_id);
    assert!(next.welcome.session_generation > first.welcome.session_generation);
    assert_ne!(
        (next.begin.self_entity_id, next.begin.self_entity_generation),
        (
            first.begin.self_entity_id,
            first.begin.self_entity_generation
        ),
    );
    assert_eq!(self_row(&next.snapshot, next.begin).x_cm, -300);
    assert!(server.shutdown().await.unwrap().clean);
}

fn test_url(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("Set {name} for the isolated P07 database"))
}

fn test_config(url: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(url, purpose)
        .unwrap_or_else(|_| panic!("Unsafe P07 fixture database"))
}

async fn test_sql(url: &str, purpose: DatabasePurpose) -> Client {
    let _ = test_config(url, purpose);
    let (client, connection) = timeout(DEADLINE, tokio_postgres::connect(url, NoTls))
        .await
        .expect("isolated SQL connection deadline")
        .unwrap_or_else(|_| panic!("isolated SQL owner connection failed"));
    tokio::spawn(connection);
    client
}

fn content_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

fn fixture_catalog() -> Catalog {
    load_catalog(&content_path()).unwrap()
}

fn config(dev: bool) -> ServerConfig {
    let local = "127.0.0.1:0".parse().unwrap();
    ServerConfig::new(local, local, dev, Some(ORIGIN.into())).unwrap()
}

fn new_token() -> [u8; 32] {
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    token
}

struct TokenFile(PathBuf);

impl Drop for TokenFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn issue_with_cli(url: &str) -> [u8; 32] {
    let salt = u64::from_le_bytes(new_token()[..8].try_into().unwrap());
    let file = TokenFile(env::temp_dir().join(format!("tbg-origins-p07-{:016x}.token", salt)));
    let command = Command::new(env!("CARGO_BIN_EXE_tbg-world-server"))
        .args(["issue", "--dev"])
        .arg(&file.0)
        .env("TBG_ORIGINS_DB_URL", url)
        .env("TBG_ORIGINS_CONTENT_DIR", content_path())
        .env_remove("TBG_ORIGINS_GAME_BIND")
        .env_remove("TBG_ORIGINS_OPS_BIND")
        .env_remove("TBG_ORIGINS_BROWSER_ORIGIN")
        .output()
        .expect("run local issuer");
    assert!(command.status.success(), "credential issuance CLI failed");
    let raw = fs::read_to_string(&file.0).expect("read deliberate credential handoff");
    let hex = raw.trim();
    assert!(hex.len() == 64 && hex.bytes().all(|c| c.is_ascii_hexdigit()));
    for output in [command.stdout, command.stderr] {
        assert!(
            !output
                .windows(hex.len())
                .any(|window| window == hex.as_bytes())
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&file.0).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    std::array::from_fn(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
}

async fn get_http(addr: SocketAddr, path: &str) -> String {
    timeout(DEADLINE, async {
        let mut socket = TcpStream::connect(addr).await.unwrap();
        socket
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let mut response = String::new();
        socket
            .take(64 * 1024)
            .read_to_string(&mut response)
            .await
            .unwrap();
        response
    })
    .await
    .expect("local HTTP response deadline")
}

async fn upgrade(address: SocketAddr, origin: Option<&str>) -> Result<Socket, Error> {
    let mut request = format!("ws://{address}/ws").into_client_request().unwrap();
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("origin", origin.parse().unwrap());
    }
    timeout(DEADLINE, connect_async(request))
        .await
        .expect("local WebSocket upgrade deadline")
        .map(|(socket, _)| socket)
}

async fn assert_upgrade_status(address: SocketAddr, origin: Option<&str>, status: u16) {
    let Err(Error::Http(response)) = upgrade(address, origin).await else {
        panic!("expected a denied WebSocket upgrade");
    };
    assert_eq!(response.status().as_u16(), status);
}

fn hello(digest: [u8; 32], token: [u8; 32]) -> Vec<u8> {
    encode_client(&ClientMsg::Hello(Hello {
        catalog_digest: digest,
        dev_credential: token,
    }))
    .unwrap()
}

async fn reject_hello(address: SocketAddr, bytes: &[u8], error: ProtocolErrorCode) {
    let mut socket = upgrade(address, None).await.unwrap();
    socket
        .send(Message::Binary(bytes.to_vec().into()))
        .await
        .unwrap();
    assert_eq!(
        next_server(&mut socket).await,
        ServerMsg::ProtocolError(error)
    );
}

async fn reject_oversized(address: SocketAddr) {
    let mut socket = upgrade(address, None).await.unwrap();
    socket
        .send(Message::Binary(vec![0; 513].into()))
        .await
        .unwrap();
    expect_socket_closes(&mut socket).await;
}

async fn reject_oversized_aggregate(address: SocketAddr) {
    let mut socket = upgrade(address, None).await.unwrap();
    for (opcode, last) in [(Data::Binary, false), (Data::Continue, true)] {
        socket
            .send(Message::Frame(Frame::message(
                vec![0; 300],
                OpCode::Data(opcode),
                last,
            )))
            .await
            .unwrap();
    }
    expect_socket_closes(&mut socket).await;
}

async fn expect_socket_closes(socket: &mut Socket) {
    timeout(DEADLINE, async {
        while let Some(Ok(message)) = socket.next().await {
            if matches!(message, Message::Close(_)) {
                return;
            }
        }
    })
    .await
    .expect("WebSocket close deadline");
}

struct Bootstrap {
    welcome: Welcome,
    begin: RegionBegin,
    snapshot: Snapshot,
}

async fn enter(
    address: SocketAddr,
    origin: Option<&str>,
    digest: [u8; 32],
    token: [u8; 32],
) -> (Socket, Bootstrap) {
    let mut socket = upgrade(address, origin).await.unwrap();
    socket
        .send(Message::Binary(hello(digest, token).into()))
        .await
        .unwrap();
    let ServerMsg::Welcome(welcome) = next_server(&mut socket).await else {
        panic!("expected Welcome")
    };
    let ServerMsg::RegionBegin(begin) = next_server(&mut socket).await else {
        panic!("expected RegionBegin")
    };
    let snapshot = snapshot_at(&mut socket, begin, 0).await;
    (
        socket,
        Bootstrap {
            welcome,
            begin,
            snapshot,
        },
    )
}

async fn next_server(socket: &mut Socket) -> ServerMsg {
    timeout(DEADLINE, async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Binary(frame))) => return decode_server(&frame).unwrap(),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                _ => panic!("expected binary Origins server envelope"),
            }
        }
    })
    .await
    .expect("server envelope deadline")
}

async fn snapshot_at(socket: &mut Socket, begin: RegionBegin, sequence: u64) -> Snapshot {
    timeout(DEADLINE, async {
        loop {
            match next_server(socket).await {
                ServerMsg::Snapshot(snapshot) if snapshot.last_applied_move_seq >= sequence => {
                    assert_eq!(snapshot.region_epoch, begin.region_epoch);
                    assert!(snapshot.server_tick >= begin.begin_tick);
                    let definitions =
                        load_catalog(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content"))
                            .unwrap()
                            .public_definition_count();
                    snapshot.check_content_ordinals(definitions).unwrap();
                    return snapshot;
                }
                ServerMsg::Snapshot(_) | ServerMsg::ClimateSync(_) => {}
                ServerMsg::Ping { nonce } => send(socket, &ClientMsg::Pong { nonce }).await,
                _ => panic!("unexpected message awaiting authoritative snapshot"),
            }
        }
    })
    .await
    .expect("authoritative snapshot deadline")
}

fn self_row(snapshot: &Snapshot, begin: RegionBegin) -> EntityRow {
    *snapshot
        .rows
        .iter()
        .find(|row| {
            row.entity_id == begin.self_entity_id
                && row.entity_generation == begin.self_entity_generation
        })
        .expect("exactly the recipient's live entity lifetime")
}

async fn move_and_stop(socket: &mut Socket, begin: RegionBegin, first: Snapshot) -> EntityRow {
    send(socket, &movement(begin, 1, 1)).await;
    expect_accepted(socket, 1).await;
    let moving = snapshot_at(socket, begin, 1).await;
    assert!(self_row(&moving, begin).x_cm > self_row(&first, begin).x_cm);
    send(socket, &movement(begin, 2, 0)).await;
    expect_accepted(socket, 2).await;
    self_row(&snapshot_at(socket, begin, 2).await, begin)
}

async fn check_resync(socket: &mut Socket, initial: RegionBegin, final_row: EntityRow) {
    send(
        socket,
        &ClientMsg::Resync(Resync {
            client_seq: 3,
            known_region_epoch: initial.region_epoch,
            known_view_seq: 0,
        }),
    )
    .await;
    expect_accepted(socket, 3).await;
    let ServerMsg::RegionBegin(begin) = next_server(socket).await else {
        panic!("expected the reliable resync epoch barrier");
    };
    assert_eq!(begin.region_epoch, initial.region_epoch + 1);
    assert_eq!(begin.self_entity_id, initial.self_entity_id);
    let view = snapshot_at(socket, begin, 0).await;
    assert_eq!(view.last_resolved_client_seq, 3);
    assert_eq!(self_row(&view, begin), final_row);
}

fn movement(begin: RegionBegin, client_seq: u64, dir_x: i8) -> ClientMsg {
    ClientMsg::Intent(Intent {
        region_epoch: begin.region_epoch,
        client_seq,
        kind: IntentKind::Move { dir_x, dir_z: 0 },
    })
}

async fn send(socket: &mut Socket, message: &ClientMsg) {
    socket
        .send(Message::Binary(encode_client(message).unwrap().into()))
        .await
        .unwrap();
}

async fn expect_accepted(socket: &mut Socket, seq: u64) {
    timeout(DEADLINE, async {
        loop {
            match next_server(socket).await {
                ServerMsg::IntentResult(result) => {
                    assert_eq!(result.client_seq, seq);
                    assert_eq!(result.result_code, ResultCode::Accepted);
                    return;
                }
                ServerMsg::Snapshot(_) | ServerMsg::ClimateSync(_) => {}
                ServerMsg::Ping { nonce } => send(socket, &ClientMsg::Pong { nonce }).await,
                _ => panic!("unexpected message awaiting intent result"),
            }
        }
    })
    .await
    .expect("intent result deadline");
}
