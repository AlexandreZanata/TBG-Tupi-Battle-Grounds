//! Exercise durable clan membership through the preview account API and binary game socket.

use std::{
    env,
    net::{SocketAddr, TcpListener},
    path::PathBuf,
    process::{Child, Command},
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tbg_world_backend::ids::{hex_decode, hex_encode};
use tbg_world_protocol::{
    ClientMsg, ExpansionPanel, ExpansionRequest, Hello, ResultCode, ServerMsg, decode_server,
    encode_client,
};
use tbg_world_server::{
    load_catalog,
    persistence::{DatabaseConfig, DatabasePurpose},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const DEADLINE: Duration = Duration::from_secs(8);
const ACCOUNT_ORIGIN: &str = "https://origins-fixture.example.invalid";
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Preview {
    server: Child,
    address: SocketAddr,
    digest: [u8; 32],
}

impl Preview {
    async fn start() -> Self {
        let migrator = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").expect("isolated PostgreSQL");
        let runtime = env::var("TBG_ORIGINS_TEST_RUNTIME_URL").expect("isolated PostgreSQL");
        assert!(DatabaseConfig::parse_test(&migrator, DatabasePurpose::Migrate).is_ok());
        assert!(DatabaseConfig::parse_test(&runtime, DatabasePurpose::Runtime).is_ok());
        let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let digest = load_catalog(&content).unwrap().digest();
        let reserved = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = reserved.local_addr().unwrap();
        let command = || {
            let mut command = Command::new(env!("CARGO_BIN_EXE_tbg-world-server"));
            command
                .env("TBG_ORIGINS_MIGRATOR_URL", &migrator)
                .env("TBG_ORIGINS_DB_URL", &runtime)
                .env("TBG_ORIGINS_CONTENT_DIR", &content)
                .env("TBG_ORIGINS_GAME_BIND", address.to_string())
                .env("TBG_ORIGINS_OPS_BIND", "127.0.0.1:0")
                .env("TBG_ORIGINS_ACCOUNT_ORIGIN", ACCOUNT_ORIGIN)
                .env_remove("TBG_ORIGINS_SENDMAIL")
                .env_remove("TBG_ORIGINS_BROWSER_ORIGIN")
                .env_remove("TBG_EDGE_RUNTIME_SOCKET")
                .env_remove("TBG_HANDOFF_IMAGE")
                .env_remove("TBG_HANDOFF_RESTORE");
            command
        };
        assert!(command().arg("migrate").status().unwrap().success());
        drop(reserved);
        let server = command().args(["serve", "--preview"]).spawn().unwrap();
        let preview = Self {
            server,
            address,
            digest,
        };
        timeout(DEADLINE, async {
            while TcpStream::connect(address).await.is_err() {
                sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("preview game listener ready");
        preview
    }

    async fn register(&self) -> ([u8; 32], [u8; 32]) {
        let mut key = [0; 32];
        getrandom::fill(&mut key).unwrap();
        let session = self.account("key_register", key).await;
        (key, session)
    }

    async fn account(&self, action: &str, key: [u8; 32]) -> [u8; 32] {
        let body = json!({"action":action,"key":hex_encode(&key),"appearance":"human_base"});
        let body = if action == "key_login" {
            json!({"action":action,"key":hex_encode(&key)})
        } else {
            body
        }
        .to_string();
        let request = format!(
            "POST /account/api HTTP/1.1\r\nHost: {}\r\nOrigin: {ACCOUNT_ORIGIN}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            self.address,
            body.len()
        );
        let mut stream = TcpStream::connect(self.address).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        timeout(DEADLINE, stream.read_to_string(&mut response))
            .await
            .unwrap()
            .unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        assert_eq!(headers.split_whitespace().nth(1), Some("200"), "{action}");
        let reply: Value = serde_json::from_str(body).unwrap();
        hex_decode(reply["session"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap()
    }

    async fn connect(&self, credential: [u8; 32]) -> Client {
        let (mut socket, _) = timeout(DEADLINE, connect_async(format!("ws://{}/ws", self.address)))
            .await
            .unwrap()
            .unwrap();
        send(
            &mut socket,
            ClientMsg::Hello(Hello {
                catalog_digest: self.digest,
                dev_credential: credential,
            }),
        )
        .await;
        let ServerMsg::Welcome(welcome) = read(&mut socket).await else {
            panic!("preview account could not attach");
        };
        let ServerMsg::RegionBegin(region) = read(&mut socket).await else {
            panic!("missing reliable region barrier");
        };
        Client {
            socket,
            character: welcome.character_id,
            balance: welcome.wallet_balance,
            epoch: region.region_epoch,
            entity: (region.self_entity_id, region.self_entity_generation),
            sequence: 0,
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

struct Client {
    socket: Socket,
    character: u64,
    balance: u64,
    epoch: u64,
    entity: (u64, u64),
    sequence: u64,
}

impl Client {
    async fn clan(&mut self, body: Value) -> Value {
        self.panel(ExpansionPanel::Clan, body).await
    }

    async fn panel(&mut self, panel: ExpansionPanel, body: Value) -> Value {
        self.sequence += 1;
        send(
            &mut self.socket,
            ClientMsg::Expansion(ExpansionRequest {
                client_seq: self.sequence,
                region_epoch: self.epoch,
                panel,
                body: body.to_string(),
            }),
        )
        .await;
        timeout(DEADLINE, async {
            let mut result = None;
            loop {
                match read(&mut self.socket).await {
                    ServerMsg::Expansion(reply) if reply.client_seq == self.sequence => {
                        assert_eq!(reply.panel, panel);
                        result = Some(serde_json::from_str(&reply.body).unwrap());
                    }
                    ServerMsg::IntentResult(receipt) if receipt.client_seq == self.sequence => {
                        assert_eq!(receipt.result_code, ResultCode::Accepted);
                        return result.expect("private clan result precedes the acknowledgement");
                    }
                    _ => {}
                }
            }
        })
        .await
        .expect("clan command delivery deadline")
    }
}

async fn send(socket: &mut Socket, command: ClientMsg) {
    timeout(
        DEADLINE,
        socket.send(Message::Binary(encode_client(&command).unwrap().into())),
    )
    .await
    .unwrap()
    .unwrap();
}

async fn read(socket: &mut Socket) -> ServerMsg {
    timeout(DEADLINE, async {
        loop {
            match socket.next().await.unwrap().unwrap() {
                Message::Binary(bytes) => return decode_server(&bytes).unwrap(),
                Message::Ping(_) | Message::Pong(_) => {}
                _ => panic!("preview socket closed before delivering the expected message"),
            }
        }
    })
    .await
    .unwrap()
}

fn change(operation: u64, revision: u64, clan: Option<&str>, body: Value) -> Value {
    json!({
        "action":"change",
        "operation":operation,
        "revision":revision,
        "clan":clan,
        "change":body
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires isolated PostgreSQL through scripts/origins-db-fixture.sh"]
async fn c019_live_preview_clan_membership_and_reconnect() {
    let preview = Preview::start().await;
    let (_, leader_credential) = preview.register().await;
    let (recruit_key, recruit_credential) = preview.register().await;
    let mut leader = preview.connect(leader_credential).await;
    let mut recruit = preview.connect(recruit_credential).await;
    let name = format!("Canopy {}", leader.character);
    let tag = format!("C{:04X}", leader.character & 0xffff);
    let created = leader
        .clan(change(
            51,
            0,
            None,
            json!({
                "kind":"create","name":name,"tag":tag,"description":"Preview witness"
            }),
        ))
        .await;
    assert_eq!(created["status"], "ok");
    let clan = created["clan"]["id"].as_str().unwrap();
    assert_eq!(created["clan"]["role"], "leader");
    assert_eq!(created["clan"]["tag"], tag.as_str());

    let invited = leader
        .clan(change(
            52,
            created["clan"]["revision"].as_u64().unwrap(),
            Some(clan),
            json!({"kind":"invite","target":recruit.character}),
        ))
        .await;
    assert_eq!(invited["status"], "ok");
    let invites = recruit.clan(json!({"action":"invites"})).await;
    let invitation = &invites["tickets"][0];
    assert_eq!(invitation["clan"], clan);
    let accepted = recruit
        .clan(change(
            61,
            invitation["revision"].as_u64().unwrap(),
            None,
            json!({"kind":"accept","ticket":invitation["id"]}),
        ))
        .await;
    assert_eq!(accepted["status"], "ok");
    assert_eq!(accepted["clan"]["role"], "recruit");

    let revision = accepted["clan"]["revision"].as_u64().unwrap();
    let denied = recruit
        .clan(change(
            62,
            revision,
            Some(clan),
            json!({"kind":"set_role","target":recruit.character,"role":"officer"}),
        ))
        .await;
    assert_eq!(denied["status"], "forbidden");
    let promoted = leader
        .clan(change(
            53,
            revision,
            Some(clan),
            json!({"kind":"set_role","target":recruit.character,"role":"officer"}),
        ))
        .await;
    assert_eq!(promoted["status"], "ok");
    let original_character = recruit.character;
    let original_balance = recruit.balance;
    recruit.socket.close(None).await.unwrap();
    drop(recruit);

    let credential = preview.account("key_login", recruit_key).await;
    let mut reconnected = preview.connect(credential).await;
    assert_eq!(reconnected.character, original_character);
    assert_eq!(reconnected.balance, original_balance);
    let visible = reconnected.clan(json!({"action":"view"})).await;
    assert_eq!(visible["clan"]["id"], clan);
    assert_eq!(visible["clan"]["role"], "officer");
    let members = visible["members"].as_array().unwrap();
    assert_eq!(members.len(), 2);
    assert!(members.iter().any(|member| member["role"] == "leader"));
    assert!(members.iter().any(|member| member["role"] == "officer"));
    let peer = reconnected.entity;
    timeout(DEADLINE, async {
        loop {
            if let ServerMsg::Snapshot(snapshot) = read(&mut leader.socket).await
                && snapshot
                    .rows
                    .iter()
                    .any(|row| (row.entity_id, row.entity_generation) == peer)
            {
                break;
            }
        }
    })
    .await
    .expect("reconnected clan member visible in the current AOI");
    let affiliation = leader
        .panel(ExpansionPanel::ClanTags, json!({"entities":[peer]}))
        .await;
    assert_eq!(affiliation["entities"][0][3], tag.as_str());

    println!(
        "clan wire: 2 authenticated accounts, creation, invitation, denied role change, valid promotion, reconnect, durable roster and AOI tag"
    );
}
