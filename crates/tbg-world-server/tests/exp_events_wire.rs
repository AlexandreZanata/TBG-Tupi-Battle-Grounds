//! C020-I04/I05: exercise operator-controlled event transitions through real game frames.

use std::{env, net::SocketAddr, path::PathBuf, time::Duration};

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tbg_world_protocol::{
    ClientMsg, ExpansionPanel, ExpansionRequest, Hello, SeasonalView, ServerMsg, decode_server,
    encode_client,
};
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose, expansion_admin},
    start,
};
use tokio::{
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c020_i04_i05_manual_occurrence_survives_restart_and_clears_visual_profile() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let migration = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let catalog = load_catalog(&root).unwrap();
    let digest = catalog.digest();
    Database::migrate(&migration, &catalog).await.unwrap();
    Database::prepare_hunting(&migration, &root).await.unwrap();
    let issuer = Database::open(&runtime, &catalog).await.unwrap();
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    issuer
        .issue_credential(&token, Duration::from_secs(90))
        .await
        .unwrap();
    drop(issuer);

    let bind: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let make_config = || {
        ServerConfig::new(bind, bind, true, None)
            .unwrap()
            .with_preview()
    };
    let server = start(make_config(), &runtime, catalog).await.unwrap();
    let mut client = Wire::enter(server.gameplay_addr, digest, token).await;
    assert_eq!(client.events().await, SeasonalView::default());
    let started = admin(&migration, &root, &["start-event", "forest_rebirth", "60"]).await;
    let id: i64 = started["occurrence_id"].as_i64().unwrap();
    let view = client.wait_for(Some(id)).await;
    let event = view.active.unwrap();
    assert_eq!(event.lighting, Some([152, 255, 173]));
    assert_eq!(
        event.revision,
        started["content_revision"].as_u64().unwrap()
    );
    assert!(server.shutdown().await.unwrap().clean);

    let server = start(make_config(), &runtime, load_catalog(&root).unwrap())
        .await
        .unwrap();
    let mut client = Wire::enter(server.gameplay_addr, digest, token).await;
    assert_eq!(
        client.wait_for(Some(id)).await.active.unwrap().lighting,
        event.lighting
    );
    let result = admin(
        &migration,
        &root,
        &["end-event", "forest_rebirth", &id.to_string()],
    )
    .await;
    assert_eq!(result["state"], "Closing");
    assert_eq!(client.wait_for(None).await, SeasonalView::default());
    let rows = admin(&migration, &root, &["events"]).await;
    assert_eq!(
        rows.as_array()
            .unwrap()
            .iter()
            .filter(|e| e["occurrence_id"] == id)
            .count(),
        1
    );
    assert!(server.shutdown().await.unwrap().clean);
}

fn config(name: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(
        &env::var(name).expect("isolated PostgreSQL required"),
        purpose,
    )
    .unwrap()
}

async fn admin(config: &DatabaseConfig, root: &std::path::Path, args: &[&str]) -> Value {
    let output = expansion_admin(
        config,
        root,
        "fixture-operator",
        "seasonal event witness",
        args,
    )
    .await
    .unwrap();
    serde_json::from_str(&output).unwrap()
}

struct Wire {
    socket: Socket,
    seq: u64,
    epoch: u64,
}

impl Wire {
    async fn enter(address: SocketAddr, digest: [u8; 32], token: [u8; 32]) -> Self {
        let (socket, _) = connect_async(format!("ws://{address}/ws")).await.unwrap();
        let mut wire = Self {
            socket,
            seq: 0,
            epoch: 0,
        };
        wire.send(ClientMsg::Hello(Hello {
            catalog_digest: digest,
            dev_credential: token,
        }))
        .await;
        loop {
            match wire.recv().await {
                ServerMsg::RegionBegin(begin) => wire.epoch = begin.region_epoch,
                ServerMsg::Snapshot(_) if wire.epoch > 0 => return wire,
                _ => {}
            }
        }
    }

    async fn send(&mut self, message: ClientMsg) {
        self.socket
            .send(Message::Binary(encode_client(&message).unwrap().into()))
            .await
            .unwrap();
    }

    async fn recv(&mut self) -> ServerMsg {
        timeout(Duration::from_secs(5), async {
            loop {
                if let Message::Binary(message) = self.socket.next().await.unwrap().unwrap() {
                    let message = decode_server(&message).unwrap();
                    if let ServerMsg::Ping { nonce } = message {
                        self.send(ClientMsg::Pong { nonce }).await;
                    } else {
                        return message;
                    }
                }
            }
        })
        .await
        .unwrap()
    }

    async fn events(&mut self) -> SeasonalView {
        self.seq += 1;
        self.send(ClientMsg::Expansion(ExpansionRequest {
            client_seq: self.seq,
            region_epoch: self.epoch,
            panel: ExpansionPanel::Events,
            body: "{}".into(),
        }))
        .await;
        loop {
            if let ServerMsg::Expansion(notice) = self.recv().await
                && notice.client_seq == self.seq
            {
                return serde_json::from_str(&notice.body).unwrap();
            }
        }
    }

    async fn wait_for(&mut self, id: Option<i64>) -> SeasonalView {
        timeout(Duration::from_secs(8), async {
            loop {
                let view = self.events().await;
                if view.active.as_ref().map(|e| e.occurrence) == id {
                    return view;
                }
                sleep(Duration::from_millis(350)).await;
            }
        })
        .await
        .unwrap()
    }
}
