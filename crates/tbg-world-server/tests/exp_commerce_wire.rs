//! Exercise the live preview market over binary WebSocket with isolated PostgreSQL accounts.

use std::{
    env,
    net::SocketAddr,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tbg_world_backend::ids::Uuid128;
use tbg_world_protocol::{
    ClientMsg, ExpansionPanel, ExpansionRequest, Hello, RegionBegin, ResultCode, ServerMsg,
    Welcome, decode_server, encode_client,
};
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose, credential_digest},
    start,
};
use tokio::{net::TcpStream, time::timeout};
use tokio_postgres::{Client, NoTls};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const WAIT: Duration = Duration::from_secs(6);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Player {
    id: i64,
    token: [u8; 32],
}

impl Player {
    async fn at_trader(issuer: &Database, sql: &Client, x: i32) -> Self {
        let character = issuer
            .issue_credential(&secret(), Duration::from_secs(60))
            .await
            .unwrap();
        let id = i64::try_from(character.character.get()).unwrap();
        let token = secret();
        sql.execute(
            "INSERT INTO tbg_origins.preview_accounts
                (character_id,key_digest,session_digest,session_expires)
             VALUES($1,$2,$3,now()+interval '5 minutes')",
            &[&id, &&secret()[..], &&credential_digest(&token)[..]],
        )
        .await
        .unwrap();
        sql.execute(
            "UPDATE tbg_origins.character_locations
             SET region_id=1,x_cm=$2,z_cm=1350 WHERE world_id=1 AND character_id=$1",
            &[&id, &x],
        )
        .await
        .unwrap();
        sql.execute(
            "INSERT INTO tbg_origins.inventory_slots (world_id,character_id,slot_index,item_id,quantity)
             VALUES(1,$1,0,'wood',6),(1,$1,1,'plant_fiber',2)",
            &[&id],
        ).await.unwrap();
        Self { id, token }
    }
}

struct WireClient {
    socket: Socket,
    welcome: Welcome,
    begin: RegionBegin,
    seq: u64,
}

impl WireClient {
    async fn attach(address: SocketAddr, player: &Player, digest: [u8; 32]) -> Self {
        let (mut socket, _) = timeout(WAIT, connect_async(format!("ws://{address}/ws")))
            .await
            .expect("preview WebSocket upgrade deadline")
            .unwrap();
        send(
            &mut socket,
            ClientMsg::Hello(Hello {
                catalog_digest: digest,
                dev_credential: player.token,
            }),
        )
        .await;
        let ServerMsg::Welcome(welcome) = receive(&mut socket).await else {
            panic!("fixture preview session must be admitted");
        };
        assert_eq!(welcome.character_id, player.id as u64);
        let ServerMsg::RegionBegin(begin) = receive(&mut socket).await else {
            panic!("preview session must enter a region");
        };
        assert_eq!(begin.region_id, 1);
        Self {
            socket,
            welcome,
            begin,
            seq: 0,
        }
    }

    async fn trade(&mut self, body: Value) -> Value {
        self.seq += 1;
        send(
            &mut self.socket,
            ClientMsg::Expansion(ExpansionRequest {
                client_seq: self.seq,
                region_epoch: self.begin.region_epoch,
                panel: ExpansionPanel::Commerce,
                body: body.to_string(),
            }),
        )
        .await;
        timeout(WAIT, async {
            loop {
                match receive(&mut self.socket).await {
                    ServerMsg::Expansion(notice) if notice.client_seq == self.seq => {
                        assert_eq!(notice.panel, ExpansionPanel::Commerce);
                        return serde_json::from_str(&notice.body).unwrap();
                    }
                    ServerMsg::IntentResult(result) if result.client_seq == self.seq => {
                        assert_eq!(result.result_code, ResultCode::Accepted);
                    }
                    _ => {}
                }
            }
        })
        .await
        .expect("commerce result deadline")
    }

    async fn observes_iron(&mut self) {
        timeout(WAIT, async {
            loop {
                if let ServerMsg::Forage(view) = receive(&mut self.socket).await
                    && view
                        .inventory
                        .stacks
                        .iter()
                        .any(|item| item.item_id == "iron_ore" && item.quantity == 1)
                {
                    return;
                }
            }
        })
        .await
        .expect("reconnected inventory projection deadline");
    }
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
                Some(Ok(Message::Binary(bytes))) => {
                    let message = decode_server(&bytes).unwrap();
                    if let ServerMsg::Ping { nonce } = message {
                        send(socket, ClientMsg::Pong { nonce }).await;
                    } else {
                        return message;
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => panic!("expected a live preview socket"),
            }
        }
    })
    .await
    .expect("preview server packet deadline")
}

fn secret() -> [u8; 32] {
    let mut random = [0; 32];
    getrandom::fill(&mut random).unwrap();
    random
}

fn order(revision: u64, offer: &str, quantity: u16) -> Value {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let operation = Uuid128::v7_at(u64::try_from(now.as_millis()).unwrap()).unwrap();
    json!({
        "action": "execute", "vendor": "resource_trader",
        "entry": offer, "quantity": quantity, "revision": revision,
        "operation": operation.to_hyphenated()
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c016_be007_preview_wire_market_and_reconnect() {
    let migrator_url =
        env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").expect("disposable PostgreSQL required");
    let runtime_url =
        env::var("TBG_ORIGINS_TEST_RUNTIME_URL").expect("disposable PostgreSQL required");
    let migration = DatabaseConfig::parse_test(&migrator_url, DatabasePurpose::Migrate).unwrap();
    let runtime = DatabaseConfig::parse_test(&runtime_url, DatabasePurpose::Runtime).unwrap();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = load_catalog(&content).unwrap();
    let digest = catalog.digest();
    Database::migrate(&migration, &catalog).await.unwrap();
    Database::prepare_hunting(&migration, &content)
        .await
        .unwrap();
    let (sql, connection) = tokio_postgres::connect(&migrator_url, NoTls).await.unwrap();
    tokio::spawn(connection);
    let issuer = Database::open(&runtime, &catalog).await.unwrap();
    let player_a = Player::at_trader(&issuer, &sql, 970).await;
    let player_b = Player::at_trader(&issuer, &sql, 1130).await;
    drop(issuer);

    let bind = "127.0.0.1:0".parse().unwrap();
    let config = ServerConfig::new(bind, bind, false, None)
        .unwrap()
        .with_preview();
    let server = start(config, &runtime, catalog).await.unwrap();
    let address = server.gameplay_addr;
    let mut a = WireClient::attach(address, &player_a, digest).await;
    let mut b = WireClient::attach(address, &player_b, digest).await;

    let browse = a.trade(json!({"action":"browse", "page":0})).await;
    assert_eq!(browse["vendor"]["id"], "resource_trader");
    let revision = browse["entry"]["revision"].as_u64().unwrap();
    let unaffordable = a.trade(order(revision, "last_iron_ore", 1)).await;
    assert_eq!(unaffordable["status"], "InsufficientCoins");
    assert_eq!(unaffordable["entry"]["stock"], 1);

    for client in [&mut a, &mut b] {
        let receipt = client.trade(order(revision, "sell_wood", 6)).await;
        assert_eq!(receipt["status"], "Applied");
        assert_eq!(receipt["balance"], 24);
    }
    let barter = a.trade(order(revision, "exchange_fiber", 1)).await;
    assert_eq!(barter["status"], "Applied");
    assert_eq!(barter["entry"]["inputs"][0]["owned"], 0);
    assert_eq!(barter["entry"]["outputs"][0]["id"], "stone");
    assert_eq!(barter["entry"]["outputs"][0]["owned"], 1);

    let order_a = order(revision, "last_iron_ore", 1);
    let order_b = order(revision, "last_iron_ore", 1);
    let (reply_a, reply_b) = tokio::join!(a.trade(order_a.clone()), b.trade(order_b.clone()));
    let (winner, winning_order, settled, rejected) =
        match (reply_a["status"].as_str(), reply_b["status"].as_str()) {
            (Some("Applied"), Some("SoldOut")) => (player_a, order_a, reply_a, reply_b),
            (Some("SoldOut"), Some("Applied")) => (player_b, order_b, reply_b, reply_a),
            result => panic!("the last item must have one durable winner, got {result:?}"),
        };
    assert_eq!(rejected["balance"], 24);
    assert_eq!(settled["balance"], 12);
    assert_eq!(settled["entry"]["stock"], 0);
    drop((a, b));

    let mut relog = WireClient::attach(address, &winner, digest).await;
    assert_eq!(relog.welcome.wallet_balance, 12);
    relog.observes_iron().await;
    let replay = relog.trade(winning_order.clone()).await;
    assert_eq!(replay["status"], "Applied");
    assert_eq!(replay["wallet_revision"], settled["wallet_revision"]);
    let operation = winning_order["operation"].as_str().unwrap();
    let row = sql
        .query_one(
            "SELECT (SELECT count(*) FROM tbg_origins.wallet_transactions
                   WHERE operation_id=$1::text::uuid),
                (SELECT count(*) FROM tbg_origins.item_transactions
                   WHERE operation_id=$1::text::uuid),
                (SELECT remaining FROM tbg_origins.npc_exchange_stock
                   WHERE world_id=1 AND shop_id='resource_trader' AND offer_id='last_iron_ore')",
            &[&operation],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i32>(2)
        ),
        (1, 1, 0)
    );
    drop(relog);
    assert!(server.shutdown().await.unwrap().clean);
}
