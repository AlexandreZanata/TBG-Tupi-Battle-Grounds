//! Real PostgreSQL and loopback WebSocket exercise of shared authoritative views.

use std::{env, net::SocketAddr, path::Path, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tbg_world_core::{ENTER_RADIUS_CM, EXIT_RADIUS_CM, content::Catalog};
use tbg_world_protocol::{
    ClientMsg, ClientView, EntityRow, Hello, Intent, IntentKind, RegionBegin, ResultCode,
    ServerMsg, Snapshot, Welcome, WireError, decode_server, encode_client,
};
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose, StoredCharacter},
    start,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_postgres::{Client, NoTls};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const IO_DEADLINE: Duration = Duration::from_secs(6);
const RETIREMENT_DEADLINE: Duration = Duration::from_secs(15);
const CATALOG_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
const WEST_START: i32 = -ENTER_RADIUS_CM / 2;
const EAST_START: i32 = ENTER_RADIUS_CM / 2;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c006_c008_c009_c010_c024_live_multiplayer_views() {
    let (catalog, runtime, tokens) = provision().await;
    let digest = catalog.digest();
    let definitions = catalog.public_definition_count();
    let bind = "127.0.0.1:0".parse().unwrap();
    let server = start(
        ServerConfig::new(bind, bind, true, None).unwrap(),
        &runtime,
        catalog,
    )
    .await
    .expect("start the real Origins server");
    let address = server.gameplay_addr;
    let mut west = WireClient::connect(address, digest, definitions, tokens[0]).await;
    let mut east = WireClient::connect(address, digest, definitions, tokens[1]).await;
    let mut observer = WireClient::connect(address, digest, definitions, tokens[2]).await;
    let (west_entity, east_entity, observer_entity) = (west.begin, east.begin, observer.begin);

    assert_eq!(west_entity.region_id, east_entity.region_id);
    assert_eq!(west_entity.region_id, observer_entity.region_id);
    assert_ne!(west.welcome.character_id, east.welcome.character_id);
    let (west_initial, east_initial) =
        paired_views(&mut west, &mut east, "initial complete views", |w, e| {
            // ADR-0029 starter farm fauna also live in capital; check all three player rows.
            [west_entity, east_entity, observer_entity]
                .into_iter()
                .all(|entity| row(w, entity).is_some() && row(e, entity).is_some())
        })
        .await;
    // C006-I02/I06: exact inclusive entry and a co-located small crowd.
    assert_eq!(own(&west_initial, west_entity).x_cm, WEST_START);
    assert_eq!(own(&east_initial, east_entity).x_cm, EAST_START);
    assert_eq!(
        separation(&west_initial, west_entity, east_entity),
        ENTER_RADIUS_CM
    );
    assert_eq!(own(&west_initial, observer_entity).x_cm, WEST_START);
    assert_eq!(
        own(&west_initial, east_entity),
        own(&east_initial, east_entity)
    );
    assert_eq!(
        own(&east_initial, west_entity),
        own(&west_initial, west_entity)
    );

    // C010-I07: the observer remains charged and visible under disconnect grace.
    observer
        .socket
        .close(None)
        .await
        .expect("disconnect observer");
    drop(observer);
    move_pair(&mut west, &mut east, -1, 1).await;
    // C006-I02/C008-I05: pause the east reader while both authoritative poses
    // advance and the west reader continues to receive complete retained rows.
    let retained = west
        .view_until(
            IO_DEADLINE,
            "outward retained view during east read pause",
            |snapshot| {
                snapshot.server_tick >= west_initial.server_tick + 10
                    && snapshot.last_applied_move_seq == 1
                    && row(snapshot, east_entity).is_some()
            },
        )
        .await;
    assert!(own(&retained, west_entity).x_cm < WEST_START);
    assert!(own(&retained, east_entity).x_cm > EAST_START);
    assert!((ENTER_RADIUS_CM + 1..=EXIT_RADIUS_CM).contains(&separation(
        &retained,
        west_entity,
        east_entity
    )));
    assert!(row(&retained, observer_entity).is_some());
    assert_eq!(west.last_receipt, 1);

    let (west_exited, east_exited) = paired_views(&mut west, &mut east, "outward limit", |w, e| {
        gap(w, e, west_entity, east_entity) > EXIT_RADIUS_CM
    })
    .await;
    assert_eq!(east.last_receipt, 1);
    assert!(row(&west_exited, east_entity).is_none());
    assert!(row(&east_exited, west_entity).is_none());

    // C009-I01/I02: delivering an older full view never revives departed rows.
    let current_sequence = west.tracker.last_view_seq();
    assert_eq!(
        west.tracker.accept(&retained, definitions),
        Err(WireError::StaleView)
    );
    assert_eq!(west.tracker.last_view_seq(), current_sequence);

    move_pair(&mut west, &mut east, 1, -1).await;
    let (west_absent, east_absent) =
        paired_views(&mut west, &mut east, "inward hysteresis band", |w, e| {
            w.last_applied_move_seq == 2
                && e.last_applied_move_seq == 2
                && (ENTER_RADIUS_CM + 1..=EXIT_RADIUS_CM).contains(&gap(
                    w,
                    e,
                    west_entity,
                    east_entity,
                ))
        })
        .await;
    assert!(row(&west_absent, east_entity).is_none());
    assert!(row(&east_absent, west_entity).is_none());

    let (west_reentered, east_reentered) = paired_views(
        &mut west,
        &mut east,
        "inward inclusive admission",
        |w, e| gap(w, e, west_entity, east_entity) <= ENTER_RADIUS_CM,
    )
    .await;
    assert_eq!(
        own(&west_reentered, east_entity),
        own(&east_reentered, east_entity)
    );
    assert_eq!(
        own(&east_reentered, west_entity),
        own(&west_reentered, west_entity)
    );

    move_pair(&mut west, &mut east, 0, 0).await;
    let (_, east_stopped) = paired_views(&mut west, &mut east, "both stopped", |w, e| {
        w.last_applied_move_seq == 3 && e.last_applied_move_seq == 3
    })
    .await;
    let east_pose = own(&east_stopped, east_entity);

    // C006-I01/C010-I04: the retired observer must disappear before its
    // next lease can introduce a new lifetime for the same durable character.
    west.view_until(
        RETIREMENT_DEADLINE,
        "retired observer removed",
        |snapshot| row(snapshot, observer_entity).is_none(),
    )
    .await;
    let mut revived = WireClient::connect(address, digest, definitions, tokens[2]).await;
    let revived_entity = revived.begin;
    assert_ne!(
        (
            revived_entity.self_entity_id,
            revived_entity.self_entity_generation
        ),
        (
            observer_entity.self_entity_id,
            observer_entity.self_entity_generation
        )
    );
    let restored = west
        .view_until(IO_DEADLINE, "new observer lifetime visible", |snapshot| {
            row(snapshot, revived_entity).is_some()
        })
        .await;
    assert!(row(&restored, observer_entity).is_none());
    revived
        .socket
        .close(None)
        .await
        .expect("disconnect revived observer");
    drop(revived);

    // C003/C010: replacement keeps the same resident but fences old input
    // and old close callbacks. A writable old socket receives the reason.
    let mut replacement = WireClient::connect(address, digest, definitions, tokens[1]).await;
    assert_eq!(replacement.welcome.character_id, east.welcome.character_id);
    assert!(replacement.welcome.session_generation > east.welcome.session_generation);
    assert_eq!(replacement.begin.self_entity_id, east_entity.self_entity_id);
    let stale_move = ClientMsg::Intent(Intent {
        region_epoch: east_entity.region_epoch,
        client_seq: 4,
        kind: IntentKind::Move { dir_x: 1, dir_z: 0 },
    });
    let _ = timeout(
        IO_DEADLINE,
        east.socket
            .send(Message::Binary(encode_client(&stale_move).unwrap().into())),
    )
    .await;
    let reason = timeout(IO_DEADLINE, async {
        loop {
            match east.socket.next().await {
                Some(Ok(Message::Close(Some(reason)))) => break reason,
                Some(Ok(_)) => {}
                _ => panic!("superseded socket did not deliver a close reason"),
            }
        }
    })
    .await
    .expect("takeover close deadline");
    assert_eq!(u16::from(reason.code), 4001);
    assert_eq!(reason.reason.as_str(), "superseded");
    drop(east);
    let replacement_entity = replacement.begin;
    let first = replacement.next_snapshot().await;
    assert_eq!(own(&first, replacement_entity).x_cm, east_pose.x_cm);
    replacement.move_x(-1).await;
    let moved = replacement
        .view_until(IO_DEADLINE, "replacement remains authorized", |snapshot| {
            snapshot.last_applied_move_seq == 1
        })
        .await;
    assert!(own(&moved, replacement_entity).x_cm < east_pose.x_cm);
    replacement.move_x(0).await;
    replacement
        .view_until(IO_DEADLINE, "replacement stopped", |snapshot| {
            snapshot.last_applied_move_seq == 2
        })
        .await;

    let metrics = read_metrics(server.operations_addr).await;
    assert!(metric(&metrics, "tbg_origins_ticks_total") > west_initial.server_tick);
    assert!(metric(&metrics, "tbg_origins_snapshots_sent_total") > 3);
    // Three players share the Outpost with up to six farm capybaras and its three farmers.
    let max_rows = metric(&metrics, "tbg_origins_view_rows_max");
    let max_outpost_rows = 3 + 6 + tbg_world_core::content::FARMER_IDS.len() as u64;
    assert!(
        (3..=max_outpost_rows).contains(&max_rows),
        "unexpected max_rows={max_rows}"
    );
    assert!(metric(&metrics, "tbg_origins_views_projected_total") >= 3);
    assert!(metric(&metrics, "tbg_origins_world_step_micros_total") > 0);
    assert!(metric(&metrics, "tbg_origins_snapshot_bytes_total") > 0);
    assert_eq!(metric(&metrics, "tbg_origins_reserved_characters"), 0);
    assert_eq!(metric(&metrics, "tbg_origins_closed_superseded_total"), 1);
    assert!(
        server
            .shutdown()
            .await
            .expect("drain Origins fixture")
            .clean
    );
}

async fn provision() -> (Catalog, DatabaseConfig, [[u8; 32]; 3]) {
    let migrator_url = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL")
        .expect("run this fixture through scripts/origins-db-fixture.sh");
    let runtime_url = env::var("TBG_ORIGINS_TEST_RUNTIME_URL")
        .expect("run this fixture through scripts/origins-db-fixture.sh");
    // Validate both isolated connections before connecting or applying SQL.
    let migration = DatabaseConfig::parse_test(&migrator_url, DatabasePurpose::Migrate)
        .unwrap_or_else(|_| panic!("unsafe P08 migration configuration"));
    let runtime = DatabaseConfig::parse_test(&runtime_url, DatabasePurpose::Runtime)
        .unwrap_or_else(|_| panic!("unsafe P08 runtime configuration"));
    let catalog = load_catalog(Path::new(CATALOG_ROOT)).expect("load checked catalog");
    Database::migrate(&migration, &catalog)
        .await
        .expect("apply fixture migrations");
    let credentials = Database::open(&runtime, &catalog)
        .await
        .expect("open fixture repository");
    let (sql, connection) = timeout(IO_DEADLINE, tokio_postgres::connect(&migrator_url, NoTls))
        .await
        .expect("isolated fixture SQL connection deadline")
        .unwrap_or_else(|_| panic!("could not open isolated fixture SQL connection"));
    tokio::spawn(connection);
    let mut tokens = [[0; 32]; 3];
    for (token, x_cm) in tokens.iter_mut().zip([WEST_START, EAST_START, WEST_START]) {
        getrandom::fill(token).expect("generate a disposable credential");
        let character = credentials
            .issue_credential(token, Duration::from_secs(120))
            .await
            .expect("issue a disposable credential");
        seed_position(&sql, character, x_cm).await;
    }
    (catalog, runtime, tokens)
}

async fn seed_position(sql: &Client, character: StoredCharacter, x_cm: i32) {
    // Arrange durable fixture positions before any simulation or socket exists.
    // Movement and every subsequent projection use the normal server paths.
    let updated = sql
        .execute(
            "UPDATE tbg_origins.character_locations
         SET x_cm = $1, z_cm = 0, character_revision = character_revision + 1
         WHERE world_id = $2 AND character_id = $3 AND region_id = $4
           AND character_revision = $5",
            &[
                &x_cm,
                &i64::try_from(character.world.get()).unwrap(),
                &i64::try_from(character.character.get()).unwrap(),
                &i64::try_from(character.region.get()).unwrap(),
                &i64::try_from(character.revision.get()).unwrap(),
            ],
        )
        .await
        .expect("write guarded initial location");
    assert_eq!(updated, 1);
}

struct WireClient {
    socket: Socket,
    welcome: Welcome,
    begin: RegionBegin,
    tracker: ClientView,
    definitions: u16,
    next_input: u64,
    last_receipt: u64,
}

impl WireClient {
    async fn connect(
        address: SocketAddr,
        digest: [u8; 32],
        definitions: u16,
        credential: [u8; 32],
    ) -> Self {
        timeout(IO_DEADLINE, async {
            let (mut socket, _) = connect_async(format!("ws://{address}/ws"))
                .await
                .expect("connect real WebSocket");
            send(
                &mut socket,
                ClientMsg::Hello(Hello {
                    catalog_digest: digest,
                    dev_credential: credential,
                }),
            )
            .await;
            let ServerMsg::Welcome(welcome) = read_server(&mut socket).await else {
                panic!("expected Welcome");
            };
            let ServerMsg::RegionBegin(begin) = read_server(&mut socket).await else {
                panic!("expected the reliable region barrier");
            };
            let mut tracker = ClientView::default();
            tracker
                .begin(begin)
                .expect("apply the reliable region barrier");
            Self {
                socket,
                welcome,
                begin,
                tracker,
                definitions,
                next_input: 1,
                last_receipt: 0,
            }
        })
        .await
        .expect("WebSocket handshake deadline")
    }

    async fn move_x(&mut self, dir_x: i8) {
        let client_seq = self.next_input;
        self.next_input += 1;
        send(
            &mut self.socket,
            ClientMsg::Intent(Intent {
                client_seq,
                region_epoch: self.begin.region_epoch,
                kind: IntentKind::Move { dir_x, dir_z: 0 },
            }),
        )
        .await;
    }

    async fn next_snapshot(&mut self) -> Snapshot {
        self.view_until(IO_DEADLINE, "next complete snapshot", |_| true)
            .await
    }

    async fn view_until(
        &mut self,
        deadline: Duration,
        stage: &str,
        ready: impl Fn(&Snapshot) -> bool,
    ) -> Snapshot {
        timeout(deadline, async {
            loop {
                if let Some(snapshot) = self.read_snapshot().await
                    && ready(&snapshot)
                {
                    return snapshot;
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("view deadline: {stage}"))
    }

    async fn read_snapshot(&mut self) -> Option<Snapshot> {
        match read_server(&mut self.socket).await {
            ServerMsg::Snapshot(snapshot) => {
                self.tracker
                    .accept(&snapshot, self.definitions)
                    .expect("apply complete authoritative view");
                Some(snapshot)
            }
            ServerMsg::IntentResult(reply) => {
                assert_eq!(reply.client_seq, self.last_receipt + 1);
                assert_eq!(reply.result_code, ResultCode::Accepted);
                self.last_receipt = reply.client_seq;
                None
            }
            ServerMsg::ClimateSync(_) => None,
            other => panic!("unexpected server message: {other:?}"),
        }
    }
}

async fn move_pair(west: &mut WireClient, east: &mut WireClient, west_dir: i8, east_dir: i8) {
    tokio::join!(west.move_x(west_dir), east.move_x(east_dir));
}

/// Compare real simultaneous authoritative samples, independent of socket pace.
async fn paired_views(
    west: &mut WireClient,
    east: &mut WireClient,
    stage: &str,
    ready: impl Fn(&Snapshot, &Snapshot) -> bool,
) -> (Snapshot, Snapshot) {
    timeout(IO_DEADLINE, async {
        let (mut w, mut e) = tokio::join!(west.next_snapshot(), east.next_snapshot());
        loop {
            if w.server_tick < e.server_tick {
                w = west.next_snapshot().await;
            } else if w.server_tick > e.server_tick {
                e = east.next_snapshot().await;
            } else if ready(&w, &e) {
                return (w, e);
            } else {
                (w, e) = tokio::join!(west.next_snapshot(), east.next_snapshot());
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("paired view deadline: {stage}"))
}

async fn send(socket: &mut Socket, message: ClientMsg) {
    timeout(
        IO_DEADLINE,
        socket.send(Message::Binary(encode_client(&message).unwrap().into())),
    )
    .await
    .expect("WebSocket write deadline")
    .expect("write client envelope");
}

async fn read_server(socket: &mut Socket) -> ServerMsg {
    loop {
        match socket.next().await {
            Some(Ok(Message::Binary(bytes))) => {
                match decode_server(&bytes).expect("decode server envelope") {
                    ServerMsg::Ping { nonce } => send(socket, ClientMsg::Pong { nonce }).await,
                    message => return message,
                }
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            _ => panic!("expected an Origins server envelope"),
        }
    }
}

fn row(snapshot: &Snapshot, entity: RegionBegin) -> Option<EntityRow> {
    snapshot.rows.iter().copied().find(|row| {
        row.entity_id == entity.self_entity_id
            && row.entity_generation == entity.self_entity_generation
    })
}

fn own(snapshot: &Snapshot, entity: RegionBegin) -> EntityRow {
    row(snapshot, entity).expect("expected live entity row")
}

fn separation(snapshot: &Snapshot, west: RegionBegin, east: RegionBegin) -> i32 {
    own(snapshot, east).x_cm - own(snapshot, west).x_cm
}

fn gap(w: &Snapshot, e: &Snapshot, west: RegionBegin, east: RegionBegin) -> i32 {
    let west = own(w, west);
    let east = own(e, east);
    assert_eq!(west.z_cm, east.z_cm);
    east.x_cm - west.x_cm
}

async fn read_metrics(address: SocketAddr) -> String {
    timeout(IO_DEADLINE, async {
        let mut socket = TcpStream::connect(address)
            .await
            .expect("connect private listener");
        socket
            .write_all(
                format!("GET /metrics HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .expect("request private metrics");
        let mut report = String::new();
        socket
            .take(16 * 1024)
            .read_to_string(&mut report)
            .await
            .expect("read private metrics");
        assert!(report.starts_with("HTTP/1.1 200"));
        report
    })
    .await
    .expect("private metrics deadline")
}

fn metric(report: &str, name: &str) -> u64 {
    report
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find_map(|(key, value)| (key == name).then(|| value.parse().unwrap()))
        .unwrap_or_else(|| panic!("missing expected private metric {name}"))
}
