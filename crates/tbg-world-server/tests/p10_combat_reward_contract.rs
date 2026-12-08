//! Real PvE intent, defeat and atomic settlement evidence for C012–C016.

use std::{env, net::SocketAddr, path::Path, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tbg_world_core::{
    CharacterId, Position, RegionId, RegionRunId, SpawnOrdinal, content::Catalog,
};
use tbg_world_protocol::{
    ClientMsg, EntityLife, EntityRow, Hello, Intent, IntentKind, RegionBegin, ResultCode,
    RewardCommit, RewardNotice, RewardPhase, ServerMsg, Snapshot, Welcome, decode_server,
    encode_client,
};
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{
        Checkpoint, Database, DatabaseConfig, DatabasePurpose, RewardReceipt, RewardRequest,
        StorageError,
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
const CREDENTIAL_LIFETIME: Duration = Duration::from_secs(60);
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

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
        .expect("release of the prior fixture's storage leases")
        .unwrap();
        let (sql, connection) = timeout(DEADLINE, tokio_postgres::connect(&migration_url, NoTls))
            .await
            .expect("disposable PostgreSQL connection deadline")
            .unwrap_or_else(|_| panic!("disposable PostgreSQL connection failed"));
        tokio::spawn(connection);
        Self { runtime, sql }
    }

    /// ADR-0035: strike damage depends on the mount's genes. Riders that race for one kill get
    /// the same reference starter (every gene at 50), so either rider's strike is the same.
    async fn reference_starter(&self, character: CharacterId, coat: &str) {
        let created = self
            .sql
            .execute(
                "INSERT INTO tbg_origins.mount_instances (world_id, owner_character_id,
                    mount_content_id, origin, generation_version, vitality, strength,
                    resistance, agility, seed)
                 VALUES (1, $1, $2, 'legacy', $3, 50, 50, 50, 50, $4)",
                &[
                    &character_number(character),
                    &coat,
                    &i16::try_from(tbg_world_core::genetics::GENERATION_VERSION).unwrap(),
                    &&[0u8; 32][..],
                ],
            )
            .await
            .unwrap();
        assert_eq!(created, 1);
    }

    async fn forest_location(&self, character: CharacterId, position: Position) {
        let updated = self
            .sql
            .execute(
                "UPDATE tbg_origins.character_locations SET region_id = 2, x_cm = $2, z_cm = $3
             WHERE world_id = 1 AND character_id = $1",
                &[&character_number(character), &position.x_cm, &position.z_cm],
            )
            .await
            .unwrap();
        assert_eq!(updated, 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c012_c013_c016_real_mounted_strikes_settle_one_private_defeat_reward() {
    let fixture = Fixture::open().await;
    let catalog = catalog();
    let creature = catalog.creature();
    let home = catalog
        .region(creature.region_key())
        .unwrap()
        .spawn_pad_position(creature.home_pad_key())
        .unwrap();
    let issuer = Database::open(&fixture.runtime, &catalog).await.unwrap();
    let [hunter_token, rival_token, distant_token, capital_token] =
        std::array::from_fn(|_| token());
    let hunter = issuer
        .issue_credential(&hunter_token, CREDENTIAL_LIFETIME)
        .await
        .unwrap();
    let rival = issuer
        .issue_credential(&rival_token, CREDENTIAL_LIFETIME)
        .await
        .unwrap();
    let distant = issuer
        .issue_credential(&distant_token, CREDENTIAL_LIFETIME)
        .await
        .unwrap();
    issuer
        .issue_credential(&capital_token, CREDENTIAL_LIFETIME)
        .await
        .unwrap();
    fixture
        .forest_location(hunter.character, Position::new(home.x_cm - 180, home.z_cm))
        .await;
    fixture
        .forest_location(rival.character, Position::new(home.x_cm + 190, home.z_cm))
        .await;
    fixture
        .forest_location(distant.character, Position::new(home.x_cm - 900, home.z_cm))
        .await;
    for rider in [hunter.character, rival.character] {
        fixture
            .reference_starter(rider, catalog.mount().key())
            .await;
    }
    drop(issuer);

    let digest = catalog.digest();
    let server = start(config(), &fixture.runtime, catalog).await.unwrap();
    let address = server.gameplay_addr;
    let mut hero = WireClient::enter(address, hunter_token, digest).await;
    let mut challenger = WireClient::enter(address, rival_token, digest).await;
    let mut observer = WireClient::enter(address, distant_token, digest).await;
    let mut outsider = WireClient::enter(address, capital_token, digest).await;
    let before = hero.view(|view| creature_row(view).is_some()).await;
    let target = creature_row(&before).copied().unwrap();
    assert_eq!(target.hp, target.max_hp);
    assert_eq!(self_row(&before, hero.begin).content_ref, 2);
    assert_eq!(hero.welcome.wallet_balance, 0);
    let target_key = (target.entity_id, target.entity_generation);

    assert!(matches!(
        outsider.attack_result(target_key).await,
        ResultCode::UnknownTarget | ResultCode::RuleRejected,
    ));
    assert_eq!(
        observer.attack_result(target_key).await,
        ResultCode::RuleRejected
    );
    assert_eq!(
        hero.attack_result((u64::MAX, 1)).await,
        ResultCode::UnknownTarget
    );
    assert_eq!(hero.attack_result(target_key).await, ResultCode::Accepted);
    assert_eq!(
        hero.attack_result(target_key).await,
        ResultCode::RuleRejected
    );
    // ADR-0035: the creature's genes set its armor, so one strike is measured rather than
    // assumed. Every later strike from the same mount removes exactly as much.
    let ready = ready_view(&mut hero).await;
    let mut remaining = creature_row(&ready).unwrap().hp;
    let strike = target.max_hp - remaining;
    assert!(strike > 0 && remaining > 0);
    // Wear the creature down until the next strike from either rider is lethal.
    while remaining > strike {
        assert_eq!(hero.attack_result(target_key).await, ResultCode::Accepted);
        let ready = ready_view(&mut hero).await;
        let next = creature_row(&ready).unwrap().hp;
        assert_eq!(next, remaining - strike);
        remaining = next;
    }

    let (a, b) = tokio::join!(
        hero.attack_result(target_key),
        challenger.attack_result(target_key)
    );
    let (winner, loser, winner_token, owner) = match (a, b) {
        (ResultCode::Accepted, ResultCode::UnknownTarget | ResultCode::RuleRejected) => {
            (&mut hero, &mut challenger, hunter_token, hunter.character)
        }
        (ResultCode::UnknownTarget | ResultCode::RuleRejected, ResultCode::Accepted) => {
            (&mut challenger, &mut hero, rival_token, rival.character)
        }
        _ => panic!("competing lethal strikes did not produce exactly one winner"),
    };
    let (identity, grant) = winner.confirmed_reward().await;
    assert_eq!(grant.delta, 1);
    assert_eq!((grant.balance_before, grant.balance_after), (0, 1));
    assert_eq!((grant.revision_before, grant.revision_after), (1, 2));
    let death = winner.view(|view| !has_lifetime(view, target_key)).await;
    loser
        .view(|view| view.server_tick >= death.server_tick && !has_lifetime(view, target_key))
        .await;
    observer
        .view(|view| view.server_tick >= death.server_tick && !has_lifetime(view, target_key))
        .await;
    assert!(loser.rewards.is_empty() && observer.rewards.is_empty());
    assert_eq!(
        winner.attack_result(target_key).await,
        ResultCode::UnknownTarget
    );
    assert_eq!(wallet(&fixture.sql, owner).await, (1, 2));
    let other = if owner == hunter.character {
        rival.character
    } else {
        hunter.character
    };
    assert_eq!(wallet(&fixture.sql, other).await, (0, 1));
    let persisted = fixture
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.reward_receipts
         WHERE world_id = 1 AND region_run_id = $1::text::uuid AND spawn_ordinal = $2
           AND character_id = $3 AND result_balance = 1",
            &[
                &uuid(identity.region_run),
                &i64::try_from(identity.spawn_ordinal).unwrap(),
                &character_number(owner),
            ],
        )
        .await
        .unwrap();
    assert_eq!(persisted.get::<_, i64>(0), 1);
    assert!(server.shutdown().await.unwrap().clean);

    let restarted = start(config(), &fixture.runtime, crate::catalog())
        .await
        .unwrap();
    let recovered = WireClient::enter(restarted.gameplay_addr, winner_token, digest).await;
    assert_eq!(recovered.welcome.character_id, owner.get());
    assert_eq!(recovered.welcome.wallet_balance, 1);
    assert_eq!(recovered.welcome.wallet_revision, 2);
    assert!(restarted.shutdown().await.unwrap().clean);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c016_i02_i03_i05_i06_real_reward_replay_after_lost_result_and_failed_write() {
    let fixture = Fixture::open().await;
    let catalog = catalog();
    let authority = Database::open_authority(&fixture.runtime, &catalog)
        .await
        .unwrap();
    let token = token();
    let actor = authority
        .issue_credential(&token, CREDENTIAL_LIFETIME)
        .await
        .unwrap();
    let mut contender_token = [0; 32];
    getrandom::fill(&mut contender_token).unwrap();
    let contender = authority
        .issue_credential(&contender_token, CREDENTIAL_LIFETIME)
        .await
        .unwrap();
    let request = RewardRequest {
        world: actor.world,
        origin: RegionId::new(2).unwrap(),
        region_run: RegionRunId::new(0x00112233_4455_6677_8899_aabbccddeeff).unwrap(),
        spawn_ordinal: SpawnOrdinal::FIRST,
        beneficiary: actor.character,
        catalog_digest: catalog.digest(),
        reward_key: catalog.reward().key().to_owned(),
        currency_key: catalog.reward().currency_key().to_owned(),
        delta: u64::try_from(catalog.reward().delta()).unwrap(),
    };

    let unobserved = authority
        .try_reserve_reward()
        .unwrap()
        .dispatch(request.clone())
        .unwrap();
    timeout(DEADLINE, async {
        while wallet(&fixture.sql, actor.character).await != (1, 2) {
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("commit despite unused completion");
    drop(unobserved);
    release(authority).await;

    let restarted = Database::open_authority(&fixture.runtime, &catalog)
        .await
        .unwrap();
    let (left, right) = tokio::join!(
        settle(&restarted, request.clone()),
        settle(&restarted, request.clone())
    );
    let (left, right) = (left.unwrap(), right.unwrap());
    assert_eq!(left, right);
    assert_eq!((left.previous.balance, left.settled.balance), (0, 1));
    assert_eq!(left.settled.revision, 2);
    assert_eq!(wallet(&fixture.sql, actor.character).await, (1, 2));
    let mismatch = RewardRequest {
        beneficiary: contender.character,
        ..request.clone()
    };
    assert!(matches!(
        settle(&restarted, mismatch).await,
        Err(StorageError::Conflict)
    ));
    let mismatch = RewardRequest {
        delta: request.delta + 1,
        ..request.clone()
    };
    assert!(matches!(
        settle(&restarted, mismatch).await,
        Err(StorageError::Conflict)
    ));
    assert_eq!(wallet(&fixture.sql, contender.character).await, (0, 1));

    let sample = Checkpoint {
        world: actor.world,
        character: actor.character,
        region: actor.region,
        expected_revision: actor.revision,
        position: Position::new(200, 0),
    };
    restarted
        .try_checkpoint(sample)
        .unwrap()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        restarted.try_checkpoint(sample).unwrap().await.unwrap(),
        Err(StorageError::Conflict)
    );
    fixture
        .sql
        .batch_execute(
            "REVOKE UPDATE (balance) ON tbg_origins.character_balances FROM tbg_origins_runtime",
        )
        .await
        .unwrap();
    let fresh = RewardRequest {
        spawn_ordinal: request.spawn_ordinal.checked_next().unwrap(),
        ..request.clone()
    };
    let failure = settle(&restarted, fresh.clone()).await;
    fixture
        .sql
        .batch_execute(
            "GRANT UPDATE (balance) ON tbg_origins.character_balances TO tbg_origins_runtime",
        )
        .await
        .unwrap();
    assert!(matches!(failure, Err(StorageError::RejectedOperation)));
    assert_eq!(wallet(&fixture.sql, actor.character).await, (1, 2));
    let receipts = fixture
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.reward_receipts
         WHERE world_id = 1 AND region_run_id = $1::text::uuid AND spawn_ordinal = $2",
            &[
                &uuid(fresh.region_run.get().to_be_bytes()),
                &i64::try_from(fresh.spawn_ordinal.get()).unwrap(),
            ],
        )
        .await
        .unwrap();
    assert_eq!(receipts.get::<_, i64>(0), 0);
    let retried = settle(&restarted, fresh).await.unwrap();
    assert_eq!((retried.settled.balance, retried.settled.revision), (2, 3));
    let historical = settle(&restarted, request).await.unwrap();
    assert_eq!(
        (historical.settled.balance, historical.settled.revision),
        (1, 2)
    );
    assert_eq!(
        (historical.current.balance, historical.current.revision),
        (2, 3)
    );
    release(restarted).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c012_i06_player_defeat_waits_for_durable_respawn_and_a_new_epoch() {
    let fixture = Fixture::open().await;
    let catalog = catalog();
    let forest = catalog.region("outer-forest").unwrap();
    // C012-I06: a defeat in the forest returns the explorer to Explorer City, not the forest pad.
    let capital = catalog.region("capital").unwrap();
    let capital_id = u64::from(catalog.region_id("capital").unwrap().get());
    let spawn = capital.default_spawn_position();
    let home = forest
        .spawn_pad_position(catalog.creature().home_pad_key())
        .unwrap();
    let issuer = Database::open(&fixture.runtime, &catalog).await.unwrap();
    let token = token();
    let actor = issuer
        .issue_credential(&token, CREDENTIAL_LIFETIME)
        .await
        .unwrap();
    fixture
        .forest_location(actor.character, Position::new(home.x_cm - 180, home.z_cm))
        .await;
    drop(issuer);
    let digest = catalog.digest();
    let server = start(config(), &fixture.runtime, catalog).await.unwrap();
    let mut client = WireClient::enter(server.gameplay_addr, token, digest).await;
    let old = client.begin;
    timeout(Duration::from_secs(16), async {
        loop {
            if let ServerMsg::Snapshot(snapshot) = client.next().await
                && snapshot.region_epoch == old.region_epoch
                && self_row(&snapshot, old).life == EntityLife::Defeated
            {
                assert_eq!(self_row(&snapshot, old).hp, 0);
                break;
            }
        }
    })
    .await
    .expect("the creature can defeat a stationary player");

    client.seq += 1;
    let seq = client.seq;
    send(
        &mut client.socket,
        &ClientMsg::Intent(Intent {
            client_seq: seq,
            region_epoch: old.region_epoch,
            kind: IntentKind::Move { dir_x: 1, dir_z: 0 },
        }),
    )
    .await;
    assert_eq!(client.result(seq).await, ResultCode::RuleRejected);

    let renewed = timeout(DEADLINE, async {
        loop {
            if let ServerMsg::RegionBegin(begin) = client.next().await {
                break begin;
            }
        }
    })
    .await
    .expect("durably confirmed respawn starts a new view");
    assert_ne!(
        renewed.region_id, old.region_id,
        "the explorer left the forest"
    );
    assert_eq!(
        renewed.region_id, capital_id,
        "and woke up in Explorer City"
    );
    assert_ne!(
        (renewed.self_entity_id, renewed.self_entity_generation),
        (old.self_entity_id, old.self_entity_generation),
    );
    let view = client
        .view(|view| view.region_epoch == renewed.region_epoch)
        .await;
    let self_actor = self_row(&view, renewed);
    // ADR-0035: the mount's genes set its maximum; a respawn restores all of it.
    assert_eq!(
        (self_actor.hp, self_actor.life),
        (self_actor.max_hp, EntityLife::Live)
    );
    assert_eq!((self_actor.x_cm, self_actor.z_cm), (spawn.x_cm, spawn.z_cm));
    let durable = fixture
        .sql
        .query_one(
            "SELECT x_cm, z_cm, character_revision FROM tbg_origins.character_locations
         WHERE world_id = 1 AND character_id = $1",
            &[&character_number(actor.character)],
        )
        .await
        .unwrap();
    assert_eq!(
        (durable.get::<_, i32>(0), durable.get::<_, i32>(1)),
        (spawn.x_cm, spawn.z_cm)
    );
    assert!(durable.get::<_, i64>(2) > 1);
    assert!(server.shutdown().await.unwrap().clean);
}

fn fixture_url(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("set {name} for the isolated P10 fixture"))
}

fn guarded(url: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(url, purpose)
        .unwrap_or_else(|_| panic!("unsafe P10 fixture database"))
}

fn config() -> ServerConfig {
    let bind = "127.0.0.1:0".parse().unwrap();
    ServerConfig::new(bind, bind, true, None).unwrap()
}

fn catalog() -> Catalog {
    load_catalog(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content"
    )))
    .unwrap()
}

fn token() -> [u8; 32] {
    let mut value = [0; 32];
    getrandom::fill(&mut value).unwrap();
    value
}

fn character_number(character: CharacterId) -> i64 {
    i64::try_from(character.get()).expect("fixture character fits PostgreSQL")
}

fn uuid(bytes: [u8; 16]) -> String {
    let mut value = String::with_capacity(36);
    for (offset, octet) in bytes.into_iter().enumerate() {
        use std::fmt::Write as _;
        if matches!(offset, 4 | 6 | 8 | 10) {
            value.push('-');
        }
        write!(value, "{octet:02x}").unwrap();
    }
    value
}

async fn wallet(sql: &Client, character: CharacterId) -> (i64, i64) {
    let row = sql
        .query_one(
            "SELECT balance, economy_revision FROM tbg_origins.character_balances
         WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'",
            &[&character_number(character)],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}

async fn settle(
    authority: &Database,
    request: RewardRequest,
) -> Result<RewardReceipt, StorageError> {
    timeout(DEADLINE, authority.try_reserve_reward()?.dispatch(request)?)
        .await
        .expect("reward settlement deadline")
        .map_err(|_| StorageError::UnknownOutcome)?
}

async fn release(authority: Database) {
    let mut released = authority.authority_closed().unwrap();
    drop(authority);
    timeout(DEADLINE, released.wait_for(|released| *released))
        .await
        .unwrap()
        .unwrap();
}

async fn ready_view(client: &mut WireClient) -> Snapshot {
    let sequence = client.seq;
    client
        .view(|view| {
            view.last_resolved_client_seq >= sequence
                && view.server_tick >= view.self_attack_ready_tick
        })
        .await
}

fn creature_row(snapshot: &Snapshot) -> Option<&EntityRow> {
    snapshot
        .rows
        .iter()
        .find(|row| row.content_ref == 1 && row.life == EntityLife::Live)
}

fn self_row(snapshot: &Snapshot, begin: RegionBegin) -> &EntityRow {
    snapshot
        .rows
        .iter()
        .find(|row| {
            row.entity_id == begin.self_entity_id
                && row.entity_generation == begin.self_entity_generation
        })
        .expect("exact self row")
}

fn has_lifetime(snapshot: &Snapshot, target: (u64, u64)) -> bool {
    snapshot
        .rows
        .iter()
        .any(|row| (row.entity_id, row.entity_generation) == target)
}

struct WireClient {
    socket: Socket,
    welcome: Welcome,
    begin: RegionBegin,
    seq: u64,
    rewards: Vec<RewardNotice>,
}

impl WireClient {
    async fn enter(address: SocketAddr, token: [u8; 32], catalog_digest: [u8; 32]) -> Self {
        let (mut socket, _) = timeout(DEADLINE, connect_async(format!("ws://{address}/ws")))
            .await
            .expect("fixture upgrade deadline")
            .unwrap();
        send(
            &mut socket,
            &ClientMsg::Hello(Hello {
                catalog_digest,
                dev_credential: token,
            }),
        )
        .await;
        let ServerMsg::Welcome(welcome) = receive(&mut socket).await else {
            panic!("expected Welcome")
        };
        let ServerMsg::RegionBegin(begin) = receive(&mut socket).await else {
            panic!("expected initial region")
        };
        Self {
            socket,
            welcome,
            begin,
            seq: 0,
            rewards: Vec::new(),
        }
    }

    async fn attack_result(&mut self, target: (u64, u64)) -> ResultCode {
        self.seq += 1;
        let seq = self.seq;
        let message = ClientMsg::Intent(Intent {
            client_seq: seq,
            region_epoch: self.begin.region_epoch,
            kind: IntentKind::AttackTarget {
                entity_id: target.0,
                entity_generation: target.1,
            },
        });
        send(&mut self.socket, &message).await;
        self.result(seq).await
    }

    async fn result(&mut self, seq: u64) -> ResultCode {
        timeout(DEADLINE, async {
            loop {
                if let ServerMsg::IntentResult(result) = self.next().await {
                    assert_eq!(result.client_seq, seq);
                    return result.result_code;
                }
            }
        })
        .await
        .expect("terminal sequenced result")
    }

    async fn confirmed_reward(&mut self) -> (RewardNotice, RewardCommit) {
        timeout(DEADLINE, async {
            loop {
                if let Some((notice, receipt)) = self.rewards.iter().find_map(|notice| {
                    let RewardPhase::Committed(receipt) = notice.phase else {
                        return None;
                    };
                    Some((*notice, receipt))
                }) {
                    return (notice, receipt);
                }
                let _ = self.next().await;
            }
        })
        .await
        .expect("confirmed authoritative reward")
    }

    async fn view(&mut self, select: impl Fn(&Snapshot) -> bool) -> Snapshot {
        timeout(DEADLINE, async {
            loop {
                if let ServerMsg::Snapshot(snapshot) = self.next().await
                    && select(&snapshot)
                {
                    return snapshot;
                }
            }
        })
        .await
        .expect("authoritative combat snapshot")
    }

    async fn next(&mut self) -> ServerMsg {
        let message = receive(&mut self.socket).await;
        assert!(!matches!(message, ServerMsg::ProtocolError(_)));
        if let ServerMsg::RewardNotice(notice) = &message {
            self.rewards.push(*notice);
        }
        message
    }
}

async fn send(socket: &mut Socket, message: &ClientMsg) {
    timeout(
        DEADLINE,
        socket.send(Message::Binary(encode_client(message).unwrap().into())),
    )
    .await
    .expect("fixture socket send deadline")
    .unwrap();
}

async fn receive(socket: &mut Socket) -> ServerMsg {
    timeout(DEADLINE, async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Binary(frame))) => match decode_server(&frame).unwrap() {
                    ServerMsg::Ping { nonce } => send(socket, &ClientMsg::Pong { nonce }).await,
                    message => return message,
                },
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(frame))) => panic!(
                    "unexpected fixture close code {:?}",
                    frame.map(|frame| u16::from(frame.code))
                ),
                _ => panic!("expected an active fixture WebSocket"),
            }
        }
    })
    .await
    .expect("fixture WebSocket message deadline")
}
