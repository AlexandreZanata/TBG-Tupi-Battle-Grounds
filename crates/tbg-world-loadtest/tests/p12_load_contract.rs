//! Closed workload configuration and real WebSocket/Pg19 admission evidence.

use std::{
    env,
    fs::{self, File},
    io::Write,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use tbg_world_loadtest::{Config, Credentials, Distribution, Scenario, run};
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
    start,
};

/// The tests share one fixture database and run in parallel, but only one
/// server may migrate and own it at a time (a second fails with `Busy` or
/// `Database`), so each server test holds this turn for its whole run.
static FIXTURE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[test]
fn c024_i05_c026_i03_preview_rejects_public_endpoints_and_unapproved_profiles() {
    let loopback = "127.0.0.1:8787".parse::<SocketAddr>().unwrap();
    let config = |endpoint, clients, seconds| {
        Config::new(
            endpoint,
            clients,
            seconds,
            7,
            Scenario::Spread,
            Distribution::Split,
        )
    };
    assert!(config(loopback, 25, 60).is_ok());
    assert!(config("[::1]:8787".parse().unwrap(), 1, 1).is_ok());
    assert!(config("192.0.2.1:8787".parse().unwrap(), 1, 1).is_err());
    assert!(config("0.0.0.0:8787".parse().unwrap(), 1, 1).is_err());
    assert!(config("127.0.0.1:0".parse().unwrap(), 1, 1).is_err());
    assert!(config(loopback, 0, 25).is_err());
    assert!(config(loopback, 50, 60).is_err());
    assert!(config(loopback, 25, 61).is_err());
    assert!(config(loopback, 25, 1).is_err());
    assert!(Config::new(loopback, 1, 1, 7, Scenario::Passage, Distribution::Split).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c006_i03_c008_i05_c024_i02_real_clients_admit_move_and_reconnect() {
    let _turn = FIXTURE.lock().await;
    let (server, files) = preview_server().await;
    let workload = Config::new(
        server.gameplay_addr,
        2,
        10,
        7,
        Scenario::Reconnect,
        Distribution::Capital,
    )
    .unwrap();
    let credentials = Credentials::from_directory(&workload, &files.0).unwrap();
    let report = run(workload, credentials).await.unwrap();
    let measurements = report.measurements;
    assert_eq!(measurements.connection_attempts, 4);
    assert_eq!(measurements.admitted, 4);
    assert_eq!(measurements.reconnects, 2);
    assert_eq!(measurements.admission_failures, 0);
    assert_eq!(measurements.protocol_failures, 0);
    assert_eq!(measurements.timeout_failures, 0);
    assert_eq!(measurements.transport_failures, 0);
    assert_eq!(measurements.view_rows_max, 2);
    assert!(measurements.intents_accepted >= 4 && measurements.moving_snapshots >= 4);
    assert!(measurements.sent_application_bytes > 0 && measurements.received_application_bytes > 0);
    assert!(report.downstream_application_bytes_per_second.samples >= 4);
    assert!(server.shutdown().await.unwrap().clean);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c008_i05_a_slow_reader_leaves_the_other_capital_peer_moving() {
    let _turn = FIXTURE.lock().await;
    let (server, files) = preview_server().await;
    // The real harness throttles the first reader to 750 ms between frames
    // and lets the other authenticated peer continue on its ordinary route.
    let workload = Config::new(
        server.gameplay_addr,
        2,
        5,
        7,
        Scenario::SlowReader,
        Distribution::Capital,
    )
    .unwrap();
    let credentials = Credentials::from_directory(&workload, &files.0).unwrap();
    let report = run(workload, credentials).await.unwrap();
    let observed = report.measurements;
    assert_eq!(observed.admitted, 2);
    assert_eq!(observed.view_rows_max, 2);
    assert_eq!(observed.protocol_failures, 0);
    assert_eq!(observed.transport_failures, 0);
    assert_eq!(observed.timeout_failures, 0);
    assert_eq!(observed.slow_disconnects, 0);
    // The slow reader sends no movement, so the healthy peer produced these.
    assert!(observed.intents_accepted >= 4 && observed.moving_snapshots >= 4);
    assert!(server.shutdown().await.unwrap().clean);
}

async fn preview_server() -> (tbg_world_server::RunningServer, TokenDirectory) {
    let catalog =
        load_catalog(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")).unwrap();
    let migrator = fixture_database("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = fixture_database("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    Database::migrate(&migrator, &catalog).await.unwrap();
    let issuer = Database::open(&runtime, &catalog).await.unwrap();
    let files = TokenDirectory::new();
    for index in 1..=2 {
        let mut token = [0; 32];
        getrandom::fill(&mut token).unwrap();
        // This is the durable operation used by the real issue --dev CLI.
        issuer
            .issue_credential(&token, Duration::from_secs(60))
            .await
            .unwrap();
        files.write(index, &token);
    }
    drop(issuer);

    let loopback: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let config = ServerConfig::new(loopback, loopback, true, None).unwrap();
    (start(config, &runtime, catalog).await.unwrap(), files)
}

fn fixture_database(name: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    let raw = env::var(name).unwrap_or_else(|_| panic!("run with scripts/origins-db-fixture.sh"));
    DatabaseConfig::parse_test(&raw, purpose).unwrap()
}

struct TokenDirectory(PathBuf);

impl TokenDirectory {
    fn new() -> Self {
        let mut unique = [0; 8];
        getrandom::fill(&mut unique).unwrap();
        let nonce = u64::from_ne_bytes(unique);
        let path = env::temp_dir().join(format!("tbg-p12-{}-{nonce:x}", std::process::id()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).unwrap();
        Self(path)
    }

    fn write(&self, index: usize, token: &[u8; 32]) {
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(self.0.join(format!("{index}.hex"))).unwrap();
        for byte in token {
            write!(file, "{byte:02x}").unwrap();
        }
        writeln!(file).unwrap();
    }
}

impl Drop for TokenDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
