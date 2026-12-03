//! C012, C016 and C020 evidence from the real preview socket and disposable PostgreSQL.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    env, fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};
use tbg_world_core::content::Catalog;
use tbg_world_protocol::{
    ClientMsg, ExpansionPanel, ExpansionRequest, Hello, Intent, IntentKind, RegionBegin,
    ResultCode, ServerMsg, Welcome, decode_server, encode_client,
};
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose, credential_digest, expansion_admin},
    start,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_postgres::{Client, NoTls};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const WAIT: Duration = Duration::from_secs(15);
const BOSS_KEY: &str = "ancestral_brontosaurus";
const DEVELOPMENT_HP: u64 = 4_500;
const EXPECTED_POOL: i64 = 10_000;
const PINNED_EVENT_REVISION: i32 = 3;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the disposable PostgreSQL fixture"]
async fn five_preview_accounts_defeat_boss_and_recover_receipts_and_shared_loot() {
    let fixture = Fixture::prepare().await;
    let stale = fixture.seed_event_request(-1).await;
    let credentials = fixture.seed_accounts().await;
    let service = start(
        config(),
        &fixture.runtime,
        load_catalog(&fixture.root).unwrap(),
    )
    .await
    .unwrap();
    fixture.await_stale_cancellation(stale).await;
    let encounter = fixture.seed_event_request(120).await;
    let mut bots = Vec::new();
    for &(_, token) in &credentials {
        bots.push(Bot::connect(service.gameplay_addr, fixture.catalog.digest(), token).await);
    }
    let target = wait_for_combat(&mut bots[0], encounter).await;
    for bot in &mut bots {
        bot.observe(target).await;
        assert_eq!(bot.strike(target).await, ResultCode::Accepted);
    }
    sleep(Duration::from_millis(1_050)).await;
    for bot in &mut bots {
        let _ = bot.strike(target).await;
    }
    let first = wait_for_receipt(&mut bots[0], encounter).await;
    assert!(first["settled"][0].as_u64().unwrap() > 0);
    fixture.await_completion(encounter).await;
    let original = fixture.totals(encounter).await;
    assert_eq!(
        original,
        (
            5,
            DEVELOPMENT_HP as i64,
            EXPECTED_POOL,
            EXPECTED_POOL,
            EXPECTED_POOL,
            5
        )
    );
    fixture.assert_payouts_and_scatter(encounter).await;
    let (steps, total_micros, max_micros) = read_tick_metrics(service.operations_addr).await;
    println!(
        "boss preview: participants={} effective_damage={} authorized_tc={} settled_tc={} receipts={}          world_steps={steps} total_step_us={total_micros} max_step_us={max_micros}",
        original.0, original.1, original.2, original.3, original.5,
    );
    let loot = fixture.unclaimed_drops(encounter).await;
    assert!(
        loot.len() >= 2,
        "at least two legal drops remain unclaimed for the recovery leg"
    );
    drop(bots);
    assert!(service.shutdown().await.unwrap().clean);

    fixture.place(credentials[0].0, loot[0].1, loot[0].2).await;
    fixture.place(credentials[1].0, loot[1].1, loot[1].2).await;
    let restarted = start(
        config(),
        &fixture.runtime,
        load_catalog(&fixture.root).unwrap(),
    )
    .await
    .unwrap();
    let address = restarted.gameplay_addr;
    let digest = fixture.catalog.digest();
    let (mut left, mut right) = tokio::join!(
        Bot::connect(address, digest, credentials[0].1),
        Bot::connect(address, digest, credentials[1].1)
    );
    for bot in [&mut left, &mut right] {
        let receipt = wait_for_receipt(bot, encounter).await;
        assert_eq!(
            bot.welcome.wallet_balance,
            receipt["wallet_balance"].as_u64().unwrap()
        );
        assert_eq!(receipt["hp"], 0);
    }
    timeout(WAIT, async {
        loop {
            if fixture.claimant(loot[0].0).await == Some(credentials[0].0)
                && fixture.claimant(loot[1].0).await == Some(credentials[1].0)
            {
                break;
            }
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("two eligible participants automatically collected distinct shared drops");
    let repeated = expansion_admin(
        &fixture.migration,
        &fixture.root,
        "fixture-operator",
        "retry an already settled encounter",
        &["retry-boss", &encounter.to_string()],
    )
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&repeated).unwrap()["pending"],
        0
    );
    assert_eq!(fixture.totals(encounter).await, original);
    assert!(restarted.shutdown().await.unwrap().clean);
}

async fn read_tick_metrics(address: SocketAddr) -> (u64, u64, u64) {
    let mut socket = TcpStream::connect(address).await.unwrap();
    socket
        .write_all(b"GET /metrics HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut output = String::new();
    timeout(WAIT, socket.read_to_string(&mut output))
        .await
        .unwrap()
        .unwrap();
    let value = |name: &str| {
        output
            .lines()
            .find_map(|line| {
                let (metric, value) = line.split_once(' ')?;
                metric
                    .ends_with(name)
                    .then(|| value.parse::<u64>().unwrap())
            })
            .unwrap()
    };
    (
        value("world_steps_total"),
        value("world_step_micros_total"),
        value("world_step_micros_max"),
    )
}

struct Fixture {
    migration: DatabaseConfig,
    runtime: DatabaseConfig,
    sql: Client,
    root: PathBuf,
    catalog: Catalog,
}

impl Fixture {
    async fn prepare() -> Self {
        let migrator =
            env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").expect("start the isolated fixture");
        let runtime = env::var("TBG_ORIGINS_TEST_RUNTIME_URL").expect("start the isolated fixture");
        let migration = DatabaseConfig::parse_test(&migrator, DatabasePurpose::Migrate).unwrap();
        let runtime = DatabaseConfig::parse_test(&runtime, DatabasePurpose::Runtime).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let catalog = load_catalog(&root).unwrap();
        Database::migrate(&migration, &catalog).await.unwrap();
        Database::prepare_hunting(&migration, &root).await.unwrap();
        let (sql, connection) = tokio_postgres::connect(&migrator, NoTls).await.unwrap();
        tokio::spawn(connection);
        Self {
            migration,
            runtime,
            sql,
            root,
            catalog,
        }
    }

    async fn seed_event_request(&self, end_offset: i32) -> i64 {
        let region = self.catalog.region_id("outer-forest").unwrap().get() as i64;
        let seasons: Value = serde_json::from_slice(
            &fs::read(self.root.join("backend/events/seasons.json")).unwrap(),
        )
        .unwrap();
        let seasonal = seasons["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|event| event["id"] == "ancestral_festival")
            .unwrap();
        let mut definition: Value = serde_json::from_slice(
            &fs::read(
                self.root
                    .join("backend/world_bosses/ancestral_brontosaurus.json"),
            )
            .unwrap(),
        )
        .unwrap();
        definition["bundle_revision"] = json!(PINNED_EVENT_REVISION);
        definition["rules"]["max_health"] = json!(DEVELOPMENT_HP);
        definition["rules"]["preparation_ticks"] = json!(10);
        definition["rules"]["encounter_ticks"] = json!(2_400);
        definition["rules"]["walk_step_cm"] = json!(2);
        self.sql.query_one(
            "WITH occurrence AS (
               INSERT INTO tbg_origins.world_event_occurrences (
                   world_id,event_id,occurrence_id,state,starts_at,ends_at,prepares_at,content_revision,seasonal_definition,boss_definition
               ) VALUES (1,'ancestral_festival',(extract(epoch FROM clock_timestamp()) * 1000)::bigint,'Active',
                   now()-interval '10 seconds',now()+make_interval(secs=>$1::integer),now()-interval '12 seconds',
                   $2,$3::text::jsonb,$4::text::jsonb)
               RETURNING world_id,event_id,occurrence_id
             ) INSERT INTO tbg_origins.world_boss_encounters (world_id,region_id,boss_key,event_id,occurrence_id)
               SELECT world_id,$5,$6,event_id,occurrence_id FROM occurrence RETURNING encounter_id",
            &[&end_offset, &PINNED_EVENT_REVISION, &seasonal.to_string(), &definition.to_string(), &region, &BOSS_KEY],
        ).await.unwrap().get(0)
    }

    async fn await_stale_cancellation(&self, encounter: i64) {
        timeout(WAIT, async {
            loop {
                let row = self
                    .sql
                    .query_one(
                        "SELECT state,started_at IS NULL,snapshot_json IS NULL
                    FROM tbg_origins.world_boss_encounters WHERE encounter_id=$1",
                        &[&encounter],
                    )
                    .await
                    .unwrap();
                if row.get::<_, &str>(0) == "Cancelled" {
                    assert!(row.get::<_, bool>(1));
                    assert!(row.get::<_, bool>(2));
                    break;
                }
                sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("a stale Requested boss is cancelled before admission");
    }

    async fn seed_accounts(&self) -> Vec<(i64, [u8; 32])> {
        let issuer = Database::open(&self.runtime, &self.catalog).await.unwrap();
        let positions = [(430, 730), (130, 930), (245, 1320), (615, 1320), (730, 930)];
        let mut accounts = Vec::new();
        for (x, z) in positions {
            let mut issue = [0; 32];
            let mut token = [0; 32];
            getrandom::fill(&mut issue).unwrap();
            getrandom::fill(&mut token).unwrap();
            let id = issuer
                .issue_credential(&issue, Duration::from_secs(120))
                .await
                .unwrap()
                .character
                .get() as i64;
            let key = credential_digest(&issue);
            let session = credential_digest(&token);
            self.sql.execute(
                "INSERT INTO tbg_origins.preview_accounts(character_id,key_digest,session_digest,session_expires)
                 VALUES($1,$2,$3,clock_timestamp()+interval '10 minutes')", &[&id, &&key[..], &&session[..]],
            ).await.unwrap();
            self.place(id, x, z).await;
            accounts.push((id, token));
        }
        accounts
    }

    async fn place(&self, id: i64, x: i32, z: i32) {
        let region = self.catalog.region_id("outer-forest").unwrap().get() as i64;
        assert_eq!(self.sql.execute("UPDATE tbg_origins.character_locations SET region_id=$2,x_cm=$3,z_cm=$4 WHERE world_id=1 AND character_id=$1", &[&id, &region, &x, &z]).await.unwrap(), 1);
    }

    async fn await_completion(&self, encounter: i64) {
        timeout(WAIT, async {
            loop {
                let row = self
                    .sql
                    .query_one(
                        "SELECT state FROM tbg_origins.world_boss_encounters WHERE encounter_id=$1",
                        &[&encounter],
                    )
                    .await
                    .unwrap();
                if row.get::<_, &str>(0) == "Completed" {
                    break;
                }
                sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("complete only after the full payout plan settles");
    }

    async fn totals(&self, encounter: i64) -> (i64, i64, i64, i64, i64, i64) {
        let row = self.sql.query_one(
            "SELECT count(r.character_id),e.total_damage,e.authorized_coins,COALESCE(sum(r.amount)::bigint,0),
                    COALESCE(sum(w.available)::bigint,0),
                    (SELECT count(*) FROM tbg_origins.outbox_events
                      WHERE topic='origins.world_boss.reward_settled' AND (payload_json->>'encounter_id')::bigint=$1)
             FROM tbg_origins.world_boss_encounters e JOIN tbg_origins.world_boss_rewards r USING(encounter_id)
             JOIN tbg_origins.wallet_accounts w ON w.world_id=e.world_id AND w.character_id=r.character_id AND w.currency_key='reward_token'
             WHERE e.encounter_id=$1 AND r.settled_at IS NOT NULL GROUP BY e.encounter_id", &[&encounter],
        ).await.unwrap();
        (
            row.get(0),
            row.get(1),
            row.get(2),
            row.get(3),
            row.get(4),
            row.get(5),
        )
    }

    async fn assert_payouts_and_scatter(&self, encounter: i64) {
        let rows = self
            .sql
            .query(
                "SELECT c.effective_damage,r.amount FROM tbg_origins.world_boss_rewards r
             JOIN tbg_origins.world_boss_contributions c USING(encounter_id,character_id)
             WHERE r.encounter_id=$1",
                &[&encounter],
            )
            .await
            .unwrap();
        for row in rows {
            let damage: i64 = row.get(0);
            let amount: i64 = row.get(1);
            assert!(
                (amount * DEVELOPMENT_HP as i64 - damage * EXPECTED_POOL).abs()
                    < DEVELOPMENT_HP as i64
            );
        }
        let rows = self.sql.query(
            "SELECT x_cm,z_cm FROM tbg_origins.ground_drops WHERE boss_encounter_id=$1 ORDER BY id", &[&encounter],
        ).await.unwrap();
        assert!((20..=40).contains(&rows.len()));
        let positions: Vec<(i32, i32)> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
        for (i, &(x, z)) in positions.iter().enumerate() {
            for &(other_x, other_z) in &positions[..i] {
                assert!((x - other_x).pow(2) + (z - other_z).pow(2) >= 155_i32.pow(2));
            }
        }
    }

    async fn unclaimed_drops(&self, encounter: i64) -> Vec<(i64, i32, i32)> {
        let rows = self.sql.query("SELECT id,x_cm,z_cm FROM tbg_origins.ground_drops WHERE boss_encounter_id=$1 AND claimant IS NULL ORDER BY id", &[&encounter]).await.unwrap();
        let Some(first) = rows.first() else {
            return Vec::new();
        };
        let (x, z): (i32, i32) = (first.get(1), first.get(2));
        rows.iter()
            .enumerate()
            .filter(|(index, row)| {
                *index == 0
                    || (row.get::<_, i32>(1) - x).pow(2) + (row.get::<_, i32>(2) - z).pow(2)
                        > 500_i32.pow(2)
            })
            .map(|(_, row)| (row.get(0), row.get(1), row.get(2)))
            .collect()
    }

    async fn claimant(&self, drop: i64) -> Option<i64> {
        self.sql
            .query_one(
                "SELECT claimant FROM tbg_origins.ground_drops WHERE id=$1",
                &[&drop],
            )
            .await
            .unwrap()
            .get(0)
    }
}

struct Bot {
    socket: Socket,
    welcome: Welcome,
    begin: RegionBegin,
    seq: u64,
}

impl Bot {
    async fn connect(address: SocketAddr, digest: [u8; 32], token: [u8; 32]) -> Self {
        let (mut socket, _) = timeout(WAIT, connect_async(format!("ws://{address}/ws")))
            .await
            .unwrap()
            .unwrap();
        send(
            &mut socket,
            ClientMsg::Hello(Hello {
                catalog_digest: digest,
                dev_credential: token,
            }),
        )
        .await;
        let ServerMsg::Welcome(welcome) = receive(&mut socket).await else {
            panic!("expected authenticated Welcome")
        };
        let ServerMsg::RegionBegin(begin) = receive(&mut socket).await else {
            panic!("expected initial region")
        };
        Self {
            socket,
            welcome,
            begin,
            seq: 0,
        }
    }

    async fn status(&mut self) -> Value {
        self.seq += 1;
        send(
            &mut self.socket,
            ClientMsg::Expansion(ExpansionRequest {
                client_seq: self.seq,
                region_epoch: self.begin.region_epoch,
                panel: ExpansionPanel::Boss,
                body: "{}".into(),
            }),
        )
        .await;
        loop {
            if let ServerMsg::Expansion(reply) = receive(&mut self.socket).await
                && reply.client_seq == self.seq
            {
                let body: Value = serde_json::from_str(&reply.body).unwrap();
                return body["boss"].clone();
            }
        }
    }

    async fn observe(&mut self, (id, generation): (u64, u64)) {
        loop {
            if let ServerMsg::Snapshot(view) = receive(&mut self.socket).await
                && view
                    .rows
                    .iter()
                    .any(|row| row.entity_id == id && row.entity_generation == generation)
            {
                return;
            }
        }
    }

    async fn strike(&mut self, (entity_id, entity_generation): (u64, u64)) -> ResultCode {
        self.seq += 1;
        send(
            &mut self.socket,
            ClientMsg::Intent(Intent {
                client_seq: self.seq,
                region_epoch: self.begin.region_epoch,
                kind: IntentKind::AttackTarget {
                    entity_id,
                    entity_generation,
                },
            }),
        )
        .await;
        loop {
            if let ServerMsg::IntentResult(reply) = receive(&mut self.socket).await
                && reply.client_seq == self.seq
            {
                return reply.result_code;
            }
        }
    }
}

async fn wait_for_combat(bot: &mut Bot, encounter: i64) -> (u64, u64) {
    timeout(WAIT, async {
        loop {
            let status = bot.status().await;
            if status["encounter"] == encounter && status["phase"] == 1 {
                assert_eq!(status["hp"], DEVELOPMENT_HP);
                assert_eq!(status["content_revision"], PINNED_EVENT_REVISION);
                return (
                    status["entity_id"].as_u64().unwrap(),
                    status["entity_generation"].as_u64().unwrap(),
                );
            }
            sleep(Duration::from_millis(150)).await;
        }
    })
    .await
    .expect("five authenticated preview accounts activate combat")
}

async fn wait_for_receipt(bot: &mut Bot, encounter: i64) -> Value {
    timeout(WAIT, async {
        loop {
            let status = bot.status().await;
            if status["encounter"] == encounter && status["settled"].is_array() {
                return status;
            }
            sleep(Duration::from_millis(150)).await;
        }
    })
    .await
    .expect("personal receipt published after durably crediting the wallet")
}

fn config() -> ServerConfig {
    let bind = "127.0.0.1:0".parse().unwrap();
    ServerConfig::new(bind, bind, false, None)
        .unwrap()
        .with_preview()
}

async fn send(socket: &mut Socket, message: ClientMsg) {
    socket
        .send(Message::Binary(encode_client(&message).unwrap().into()))
        .await
        .unwrap();
}

async fn receive(socket: &mut Socket) -> ServerMsg {
    timeout(WAIT, async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Binary(bytes))) => return decode_server(&bytes).unwrap(),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                _ => panic!("preview socket ended before the requested response"),
            }
        }
    })
    .await
    .expect("preview reply deadline")
}
