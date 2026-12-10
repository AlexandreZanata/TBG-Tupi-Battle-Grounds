//! Real WebSocket passage and durable PostgreSQL transfer outcomes.

use std::{env, net::SocketAddr, path::Path, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tbg_world_core::{CharacterId, Position, RegionId, content::Catalog};
use tbg_world_protocol::{
    ClientMsg, EntityRow, Hello, Intent, IntentKind, ProtocolErrorCode, RegionBegin, ResultCode,
    ServerDecoder, ServerMsg, Snapshot, TransferPhase, Welcome, encode_client,
};
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{
        Checkpoint, Database, DatabaseConfig, DatabasePurpose, StorageError, TransferDecision,
        TransferReceipt, TransferRequest,
    },
    start,
};
use tokio::{
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_postgres::{Client, NoTls};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const DEADLINE: Duration = Duration::from_secs(7);
struct Socket {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    decoder: ServerDecoder,
}

struct Fixture {
    runtime: DatabaseConfig,
    sql: Client,
}

impl Fixture {
    async fn open() -> Self {
        let migration_url = fixture_url("TBG_ORIGINS_TEST_MIGRATOR_URL");
        let runtime_url = fixture_url("TBG_ORIGINS_TEST_RUNTIME_URL");
        let migration = guarded(&migration_url, DatabasePurpose::Migrate);
        let runtime = guarded(&runtime_url, DatabasePurpose::Runtime);
        let catalog = catalog();
        timeout(DEADLINE, async {
            loop {
                match Database::migrate(&migration, &catalog).await {
                    Err(StorageError::Busy) => sleep(Duration::from_millis(25)).await,
                    result => return result,
                }
            }
        })
        .await
        .expect("prior fixture leases released")
        .unwrap();
        Database::prepare_hunting(&migration, content_root())
            .await
            .unwrap();
        let (sql, connection) = timeout(DEADLINE, tokio_postgres::connect(&migration_url, NoTls))
            .await
            .expect("disposable PostgreSQL connection deadline")
            .unwrap_or_else(|_| panic!("disposable PostgreSQL connection failed"));
        tokio::spawn(connection);
        Self { runtime, sql }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c017_i04_i05_i06_durable_receipts_fence_abort_replay_and_restart() {
    let fixture = Fixture::open().await;
    let catalog = catalog();
    let authority = Database::open_authority(&fixture.runtime, &catalog)
        .await
        .unwrap();
    let token = token();
    let actor = authority
        .issue_credential(&token, Duration::from_secs(60))
        .await
        .unwrap();
    let forest = RegionId::new(2).unwrap();
    let destination = catalog
        .region("outer-forest")
        .unwrap()
        .default_spawn_position();
    let request = TransferRequest {
        world: actor.world,
        character: actor.character,
        transfer_id: 1,
        source: actor.region,
        destination: forest,
        expected_revision: actor.revision,
        position: destination,
    };

    // Observe the durable result through another real SQL connection and drop
    // this receiver unread, as if publication failed after commit.
    let lost = authority
        .try_reserve_transfer()
        .unwrap()
        .dispatch(request, TransferDecision::Commit)
        .unwrap();
    timeout(DEADLINE, async {
        while durable(&fixture.sql, actor.character).await.0 != 2 {
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("committed transfer despite unobserved result");
    drop(lost);
    let committed = dispatch(&authority, request, TransferDecision::Commit)
        .await
        .unwrap();
    assert_eq!(committed.disposition, TransferDecision::Commit);
    assert_eq!(committed.region, forest);
    assert_eq!(committed.position, destination);
    assert_eq!(Some(committed.revision), actor.revision.checked_next());
    assert_eq!(committed.current.revision, committed.revision);
    let different = TransferRequest {
        position: Position::new(destination.x_cm + 1, destination.z_cm),
        ..request
    };
    assert!(matches!(
        dispatch(&authority, different, TransferDecision::Commit).await,
        Err(StorageError::Conflict)
    ));

    let next = TransferRequest {
        transfer_id: 2,
        source: forest,
        destination: actor.region,
        expected_revision: committed.revision,
        position: actor.position,
        ..request
    };
    let invalid = TransferRequest {
        position: Position::new(i32::MAX, 0),
        ..next
    };
    assert!(matches!(
        dispatch(&authority, invalid, TransferDecision::Commit).await,
        Err(StorageError::InvalidPlacement)
    ));
    let aborted = dispatch(&authority, next, TransferDecision::Abort)
        .await
        .unwrap();
    let late = dispatch(&authority, next, TransferDecision::Commit)
        .await
        .unwrap();
    assert_eq!(late.disposition, TransferDecision::Abort);
    assert_eq!(late.region, forest);
    assert_eq!(late.position, destination);
    assert_eq!(late.revision, aborted.revision);
    assert_eq!(Some(late.revision), committed.revision.checked_next());
    let old_receipt = dispatch(&authority, request, TransferDecision::Commit)
        .await
        .unwrap();
    assert_eq!(old_receipt.revision, committed.revision);
    assert_eq!(old_receipt.current.revision, late.revision);
    assert_eq!(old_receipt.current.region, forest);
    assert_eq!(old_receipt.current.position, destination);

    let stale = Checkpoint {
        world: actor.world,
        character: actor.character,
        region: actor.region,
        expected_revision: actor.revision,
        position: actor.position,
    };
    assert_eq!(
        authority.try_checkpoint(stale).unwrap().await.unwrap(),
        Err(StorageError::Conflict),
    );
    assert_eq!(
        authority
            .try_checkpoint(Checkpoint {
                expected_revision: committed.revision,
                region: forest,
                position: destination,
                ..stale
            })
            .unwrap()
            .await
            .unwrap(),
        Err(StorageError::Conflict),
    );
    assert_eq!(
        durable(&fixture.sql, actor.character).await,
        (2, destination, late.revision.get())
    );

    let mut closed = authority.authority_closed().unwrap();
    drop(authority);
    timeout(DEADLINE, closed.wait_for(|closed| *closed))
        .await
        .unwrap()
        .unwrap();
    let restarted = start(config(), &fixture.runtime, catalog).await.unwrap();
    let (_socket, welcome, begin, snapshot) = enter(restarted.gameplay_addr, token).await;
    assert_eq!(welcome.character_id, actor.character.get());
    assert_eq!(begin.region_id, forest.get());
    assert_eq!(position(&snapshot, begin), destination);
    assert!(restarted.shutdown().await.unwrap().clean);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c017_i01_i02_i03_i07_i08_live_round_trip_preserves_one_session_and_owner() {
    let mut fixture = Fixture::open().await;
    let catalog = catalog();
    let issuer = Database::open(&fixture.runtime, &catalog).await.unwrap();
    let traveller_token = token();
    let observer_token = token();
    let traveller = issuer
        .issue_credential(&traveller_token, Duration::from_secs(60))
        .await
        .unwrap();
    let observer_character = issuer
        .issue_credential(&observer_token, Duration::from_secs(60))
        .await
        .unwrap();
    drop(issuer);
    let capital = catalog.region("capital").unwrap();
    let road = capital
        .passages()
        .iter()
        .find(|passage| passage.destination_region() == "outer-forest")
        .unwrap();
    let boundary = capital.road_seam_goal(road).unwrap().x_cm;
    let stride = catalog.mount().step_cm();
    fixture
        .sql
        .execute(
            "UPDATE tbg_origins.character_locations SET x_cm = $2, z_cm = 0
         WHERE world_id = 1 AND character_id = $1",
            &[
                &i64::try_from(traveller.character.get()).unwrap(),
                &(boundary - stride),
            ],
        )
        .await
        .unwrap();
    fixture
        .sql
        .execute(
            "UPDATE tbg_origins.character_locations SET x_cm = $2, z_cm = 400
             WHERE world_id = 1 AND character_id = $1",
            &[
                &i64::try_from(observer_character.character.get()).unwrap(),
                &(boundary - 1600),
            ],
        )
        .await
        .unwrap();
    let forest_origin = catalog.region("outer-forest").unwrap().world_origin();
    let digest = catalog.digest();
    let server = start(config(), &fixture.runtime, catalog).await.unwrap();
    let address = server.gameplay_addr;
    let (mut traveller_socket, welcome, source, _) =
        enter_at(address, traveller_token, digest).await;
    let (mut observer, _, _, observer_first) = enter_at(address, observer_token, digest).await;
    assert!(visible(&observer_first, source));

    let guard = fixture.sql.transaction().await.unwrap();
    guard
        .query_one(
            "SELECT character_revision FROM tbg_origins.character_locations
         WHERE world_id = 1 AND character_id = $1 FOR UPDATE",
            &[&i64::try_from(traveller.character.get()).unwrap()],
        )
        .await
        .unwrap();
    send(&mut traveller_socket, &movement(source.region_epoch, 1, 1)).await;
    let pending = matching(&mut traveller_socket, |message| {
        matches!(message, ServerMsg::TransferNotice(notice) if notice.phase == TransferPhase::Pending)
    }).await;
    let ServerMsg::TransferNotice(notice) = pending else {
        unreachable!()
    };
    assert_eq!(notice.source_epoch, source.region_epoch);
    assert_eq!(notice.destination_region_id, 2);
    let mut competitor = open_socket(address, traveller_token, digest).await;
    assert_eq!(
        receive(&mut competitor).await,
        ServerMsg::ProtocolError(ProtocolErrorCode::Unavailable),
    );
    let still_source = next_snapshot(&mut observer, 1, |_| true).await;
    assert!(visible(&still_source, source));
    guard.rollback().await.unwrap();

    let destination = next_region(&mut traveller_socket, 2).await;
    assert_eq!(destination.region_epoch, source.region_epoch + 1);
    let forest_view =
        next_snapshot(&mut traveller_socket, destination.region_epoch, |_| true).await;
    let forest_position = position(&forest_view, destination);
    assert_eq!(
        forest_position,
        Position::new(boundary - forest_origin.x_cm, 0)
    );
    let removed = next_snapshot(&mut observer, 1, |snapshot| !visible(snapshot, source)).await;
    assert!(!visible(&removed, source));
    assert_eq!(
        durable(&fixture.sql, traveller.character).await,
        (2, forest_position, 2)
    );

    send(&mut traveller_socket, &movement(source.region_epoch, 2, 1)).await;
    assert_eq!(
        intent_result(&mut traveller_socket, 2).await,
        ResultCode::StaleView
    );
    send(
        &mut traveller_socket,
        &movement(destination.region_epoch, 3, -1),
    )
    .await;
    assert_eq!(
        intent_result(&mut traveller_socket, 3).await,
        ResultCode::Accepted
    );
    let returned = next_region(&mut traveller_socket, 1).await;
    assert_eq!(returned.region_epoch, destination.region_epoch + 1);
    let capital_view = next_snapshot(&mut traveller_socket, returned.region_epoch, |_| true).await;
    let capital_position = position(&capital_view, returned);
    assert_eq!(capital_position, Position::new(boundary, 0));
    assert_eq!(
        durable(&fixture.sql, traveller.character).await,
        (1, capital_position, 3)
    );
    let reappeared = next_snapshot(&mut observer, 1, |snapshot| visible(snapshot, returned)).await;
    assert!(visible(&reappeared, returned));
    assert!(!visible(&reappeared, source));

    let (_replacement, next_welcome, next_begin, _) =
        enter_at(address, traveller_token, digest).await;
    assert_eq!(next_welcome.character_id, welcome.character_id);
    assert_eq!(next_begin.region_id, 1);
    assert!(next_welcome.session_generation > welcome.session_generation);
    assert!(server.shutdown().await.unwrap().clean);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c005_c017_west_road_crosses_at_the_same_world_position_in_both_directions() {
    let fixture = Fixture::open().await;
    let catalog = catalog();
    let issuer = Database::open(&fixture.runtime, &catalog).await.unwrap();
    let token = token();
    let traveller = issuer
        .issue_credential(&token, Duration::from_secs(60))
        .await
        .unwrap();
    drop(issuer);

    let capital = catalog.region("capital").unwrap();
    let west = catalog.region("beginners-city").unwrap();
    let road = capital
        .passages()
        .iter()
        .find(|passage| passage.destination_region() == west.key())
        .unwrap();
    let boundary = capital.road_seam_goal(road).unwrap();
    let west_id = catalog.region_id(west.key()).unwrap().get();
    let west_x = capital.world_origin().x_cm + boundary.x_cm - west.world_origin().x_cm;
    fixture
        .sql
        .execute(
            "UPDATE tbg_origins.character_locations SET x_cm = $2, z_cm = 0
             WHERE world_id = 1 AND character_id = $1",
            &[
                &i64::try_from(traveller.character.get()).unwrap(),
                &(boundary.x_cm + catalog.mount().step_cm()),
            ],
        )
        .await
        .unwrap();

    let server = start(config(), &fixture.runtime, catalog).await.unwrap();
    let (mut socket, _, capital, _) = enter(server.gameplay_addr, token).await;
    send(&mut socket, &movement(capital.region_epoch, 1, -1)).await;
    let west = next_region(&mut socket, west_id).await;
    let view = next_snapshot(&mut socket, west.region_epoch, |_| true).await;
    assert_eq!(position(&view, west), Position::new(west_x, 0));
    assert_eq!(
        durable(&fixture.sql, traveller.character).await,
        (west_id, Position::new(west_x, 0), 2)
    );

    send(&mut socket, &movement(west.region_epoch, 2, -1)).await;
    let view = next_snapshot(&mut socket, west.region_epoch, |snapshot| {
        position(snapshot, west).x_cm < west_x
    })
    .await;
    assert!(position(&view, west).x_cm < west_x);

    send(&mut socket, &movement(west.region_epoch, 3, 1)).await;
    let returned = next_region(&mut socket, capital.region_id).await;
    let view = next_snapshot(&mut socket, returned.region_epoch, |_| true).await;
    assert_eq!(position(&view, returned), boundary);
    assert!(server.shutdown().await.unwrap().clean);
}

fn fixture_url(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("set {name} for the isolated P09 fixture"))
}

fn guarded(url: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(url, purpose)
        .unwrap_or_else(|_| panic!("unsafe cargo fixture database"))
}

fn config() -> ServerConfig {
    let bind = "127.0.0.1:0".parse().unwrap();
    ServerConfig::new(bind, bind, true, None).unwrap()
}

fn content_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content"))
}

fn catalog() -> Catalog {
    load_catalog(content_root()).unwrap()
}

fn token() -> [u8; 32] {
    let mut value = [0; 32];
    getrandom::fill(&mut value).unwrap();
    value
}

async fn dispatch(
    db: &Database,
    request: TransferRequest,
    decision: TransferDecision,
) -> Result<TransferReceipt, StorageError> {
    timeout(
        DEADLINE,
        db.try_reserve_transfer()?.dispatch(request, decision)?,
    )
    .await
    .expect("transfer completion deadline")
    .map_err(|_| StorageError::UnknownOutcome)?
}

async fn durable(client: &Client, character: CharacterId) -> (u64, Position, u64) {
    let row = client
        .query_one(
            "SELECT region_id, x_cm, z_cm, character_revision
         FROM tbg_origins.character_locations WHERE world_id = 1 AND character_id = $1",
            &[&i64::try_from(character.get()).unwrap()],
        )
        .await
        .unwrap();
    (
        u64::try_from(row.get::<_, i64>(0)).unwrap(),
        Position::new(row.get(1), row.get(2)),
        u64::try_from(row.get::<_, i64>(3)).unwrap(),
    )
}

async fn enter(address: SocketAddr, token: [u8; 32]) -> (Socket, Welcome, RegionBegin, Snapshot) {
    enter_at(address, token, catalog().digest()).await
}

async fn enter_at(
    address: SocketAddr,
    token: [u8; 32],
    digest: [u8; 32],
) -> (Socket, Welcome, RegionBegin, Snapshot) {
    let mut socket = open_socket(address, token, digest).await;
    let welcome = match receive(&mut socket).await {
        ServerMsg::Welcome(welcome) => welcome,
        other => panic!("expected Welcome, got {other:?}"),
    };
    let ServerMsg::RegionBegin(begin) = receive(&mut socket).await else {
        panic!("expected initial region")
    };
    let snapshot = next_snapshot(&mut socket, begin.region_epoch, |_| true).await;
    (socket, welcome, begin, snapshot)
}

async fn open_socket(address: SocketAddr, token: [u8; 32], catalog_digest: [u8; 32]) -> Socket {
    let (stream, _) = timeout(DEADLINE, connect_async(format!("ws://{address}/ws")))
        .await
        .expect("WebSocket upgrade deadline")
        .unwrap();
    let mut socket = Socket {
        stream,
        decoder: ServerDecoder::default(),
    };
    send(
        &mut socket,
        &ClientMsg::Hello(Hello {
            catalog_digest,
            dev_credential: token,
        }),
    )
    .await;
    socket
}

async fn send(socket: &mut Socket, message: &ClientMsg) {
    timeout(
        DEADLINE,
        socket
            .stream
            .send(Message::Binary(encode_client(message).unwrap().into())),
    )
    .await
    .expect("WebSocket send deadline")
    .unwrap();
}

async fn receive(socket: &mut Socket) -> ServerMsg {
    timeout(DEADLINE, async {
        loop {
            match socket.stream.next().await {
                Some(Ok(Message::Binary(frame))) => match socket.decoder.decode(&frame).unwrap() {
                    ServerMsg::Ping { nonce } => send(socket, &ClientMsg::Pong { nonce }).await,
                    message => return message,
                },
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(frame))) => panic!(
                    "expected an open fixture socket, close code {:?}",
                    frame.map(|frame| u16::from(frame.code))
                ),
                Some(Err(_)) => panic!("fixture WebSocket I/O failed"),
                None => panic!("fixture WebSocket reached EOF"),
                _ => panic!("expected a binary fixture envelope"),
            }
        }
    })
    .await
    .expect("next WebSocket message deadline")
}

async fn matching(socket: &mut Socket, select: impl Fn(&ServerMsg) -> bool) -> ServerMsg {
    timeout(DEADLINE, async {
        loop {
            let message = receive(socket).await;
            if select(&message) {
                return message;
            }
            assert!(!matches!(message, ServerMsg::ProtocolError(_)));
        }
    })
    .await
    .expect("expected authoritative message within the fixture deadline")
}

async fn next_region(socket: &mut Socket, region: u64) -> RegionBegin {
    match matching(socket, |message| {
        matches!(message, ServerMsg::RegionBegin(_))
    })
    .await
    {
        ServerMsg::RegionBegin(begin) => {
            assert_eq!(begin.region_id, region);
            begin
        }
        _ => unreachable!(),
    }
}

async fn next_snapshot(
    socket: &mut Socket,
    epoch: u64,
    select: impl Fn(&Snapshot) -> bool,
) -> Snapshot {
    match matching(socket, |message| {
        matches!(message, ServerMsg::Snapshot(snapshot)
        if snapshot.region_epoch == epoch && select(snapshot))
    })
    .await
    {
        ServerMsg::Snapshot(snapshot) => snapshot,
        _ => unreachable!(),
    }
}

fn movement(region_epoch: u64, client_seq: u64, dir_x: i8) -> ClientMsg {
    ClientMsg::Intent(Intent {
        client_seq,
        region_epoch,
        kind: IntentKind::Move { dir_x, dir_z: 0 },
    })
}

async fn intent_result(socket: &mut Socket, seq: u64) -> ResultCode {
    match matching(
        socket,
        |message| matches!(message, ServerMsg::IntentResult(result) if result.client_seq == seq),
    )
    .await
    {
        ServerMsg::IntentResult(result) => result.result_code,
        _ => unreachable!(),
    }
}

fn visible(snapshot: &Snapshot, entity: RegionBegin) -> bool {
    entity_row(snapshot, entity).is_some()
}

fn entity_row(snapshot: &Snapshot, entity: RegionBegin) -> Option<&EntityRow> {
    snapshot.rows.iter().find(|row| {
        row.entity_id == entity.self_entity_id
            && row.entity_generation == entity.self_entity_generation
    })
}

fn position(snapshot: &Snapshot, entity: RegionBegin) -> Position {
    let row = entity_row(snapshot, entity).expect("authoritative self row");
    Position::new(row.x_cm, row.z_cm)
}
