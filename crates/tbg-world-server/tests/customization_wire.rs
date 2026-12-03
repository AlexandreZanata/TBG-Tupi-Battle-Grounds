//! Verify private stable commands and public mount presentation with actual Preview sockets.

use std::{
    env,
    net::SocketAddr,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures_util::{SinkExt, StreamExt};
use tbg_world_backend::{ids::Uuid128, pg_store::commerce::mint_instance_to_inventory_tx};
use tbg_world_core::content::{Catalog, ContentId, DefinitionKind};
use tbg_world_protocol::{
    ClientMsg, Hello, Intent, IntentKind, MountAction, MountCustomizationView, MountIntent,
    MountResult, MountStyle, RegionBegin, ResultCode, ServerMsg, Snapshot, decode_server,
    encode_client,
};
use tbg_world_server::{
    RunningServer, ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose, credential_digest},
    start,
};
use tokio::{net::TcpStream, time::timeout};
use tokio_postgres::{Client, NoTls};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const WAIT: Duration = Duration::from_secs(7);
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Player {
    id: i64,
    token: [u8; 32],
}

impl Player {
    async fn create(issuer: &Database, sql: &Client, x: i32) -> Self {
        let issued = issuer
            .issue_credential(&secret(), Duration::from_secs(120))
            .await
            .unwrap();
        let id = i64::try_from(issued.character.get()).unwrap();
        let token = secret();
        sql.execute(
            "INSERT INTO tbg_origins.preview_accounts (character_id,key_digest,session_digest,session_expires)
             VALUES($1,$2,$3,now()+interval '5 minutes')",
            &[&id, &&secret()[..], &&credential_digest(&token)[..]],
        ).await.unwrap();
        sql.execute(
            "UPDATE tbg_origins.character_locations SET x_cm=$2,z_cm=-1190
             WHERE world_id=1 AND character_id=$1 AND region_id=1",
            &[&id, &x],
        )
        .await
        .unwrap();
        Self { id, token }
    }

    async fn seed(&self, admin: &mut Client) -> ([u8; 16], [u8; 16]) {
        let tx = admin.transaction().await.unwrap();
        let (raptor, _) = mint_instance_to_inventory_tx(
            &tx,
            1,
            self.id as u64,
            "reinforced_saddle",
            240,
            true,
            Uuid128::random_v4().unwrap(),
            "customization_wire_fixture",
        )
        .await
        .unwrap();
        let (carno, _) = mint_instance_to_inventory_tx(
            &tx,
            1,
            self.id as u64,
            "carnotaurus_saddle",
            220,
            false,
            Uuid128::random_v4().unwrap(),
            "customization_wire_fixture",
        )
        .await
        .unwrap();
        tx.execute(
            "INSERT INTO tbg_origins.inventory_slots (world_id,character_id,slot_index,item_id,quantity)
             VALUES (1,$1,2,'raptor_ember_skin',1)",
            &[&self.id],
        ).await.unwrap();
        tx.commit().await.unwrap();
        (raptor.0, carno.0)
    }
}

fn secret() -> [u8; 32] {
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    token
}

struct Bot {
    socket: Socket,
    begin: RegionBegin,
    seq: u64,
}

impl Bot {
    async fn join(address: SocketAddr, player: &Player, digest: [u8; 32]) -> Self {
        let (mut socket, _) = timeout(WAIT, connect_async(format!("ws://{address}/ws")))
            .await
            .expect("Preview WebSocket upgrade deadline")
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
            panic!("fixture Preview session must be admitted");
        };
        assert_eq!(welcome.character_id, player.id as u64);
        let ServerMsg::RegionBegin(begin) = receive(&mut socket).await else {
            panic!("admission must send the region fence");
        };
        assert_eq!(begin.region_id, 1);
        Self {
            socket,
            begin,
            seq: 0,
        }
    }

    async fn intent(&mut self, kind: IntentKind) -> u64 {
        self.seq += 1;
        send(
            &mut self.socket,
            ClientMsg::Intent(Intent {
                client_seq: self.seq,
                region_epoch: self.begin.region_epoch,
                kind,
            }),
        )
        .await;
        self.seq
    }

    async fn command(&mut self, command: MountIntent) -> MountCustomizationView {
        let seq = self.intent(IntentKind::Customize(command)).await;
        timeout(WAIT, async {
            loop {
                match receive(&mut self.socket).await {
                    ServerMsg::MountCustomization(reply) if reply.client_seq == seq => {
                        assert_eq!(reply.mount_ref, command.mount_ref);
                        return reply;
                    }
                    ServerMsg::IntentResult(reply) if reply.client_seq == seq => {
                        assert_eq!(reply.result_code, ResultCode::Accepted);
                    }
                    _ => {}
                }
            }
        })
        .await
        .expect("private customization result deadline")
    }

    async fn select(&mut self, mount_ordinal: u16) {
        let seq = self.intent(IntentKind::SelectMount { mount_ordinal }).await;
        timeout(WAIT, async {
            loop {
                if let ServerMsg::IntentResult(reply) = receive(&mut self.socket).await
                    && reply.client_seq == seq
                {
                    assert_eq!(reply.result_code, ResultCode::Accepted);
                    return;
                }
            }
        })
        .await
        .expect("stable selection deadline");
    }

    async fn self_form(&mut self, content_ref: u16) -> Snapshot {
        let id = self.begin.self_entity_id;
        timeout(WAIT, async {
            loop {
                if let ServerMsg::Snapshot(view) = receive(&mut self.socket).await
                    && view
                        .rows
                        .iter()
                        .any(|row| row.entity_id == id && row.content_ref == content_ref)
                {
                    return view;
                }
            }
        })
        .await
        .expect("mount form snapshot deadline")
    }

    async fn projected_style(&mut self, target: RegionBegin, style: MountStyle) {
        timeout(WAIT, async {
            loop {
                if let ServerMsg::MountStyles(public) = receive(&mut self.socket).await
                    && public.rows.iter().any(|row| {
                        row.entity_id == target.self_entity_id
                            && row.entity_generation == target.self_entity_generation
                            && row.style == style
                    })
                {
                    assert_eq!(public.region_epoch, self.begin.region_epoch);
                    return;
                }
            }
        })
        .await
        .expect("remote participant must receive the authorized style delta");
    }
}

async fn send(socket: &mut Socket, message: ClientMsg) {
    let frame = encode_client(&message).unwrap();
    socket.send(Message::Binary(frame.into())).await.unwrap();
}

async fn receive(socket: &mut Socket) -> ServerMsg {
    timeout(WAIT, async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Binary(frame))) => match decode_server(&frame).unwrap() {
                    ServerMsg::Ping { nonce } => send(socket, ClientMsg::Pong { nonce }).await,
                    message => return message,
                },
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => panic!("expected active Preview WebSocket"),
            }
        }
    })
    .await
    .expect("Preview server packet deadline")
}

fn operation(mount_ref: u16, revision: u64, action: MountAction) -> MountIntent {
    let now = u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    MountIntent {
        mount_ref,
        action,
        revision,
        operation: Uuid128::v7_at(now).unwrap().0,
    }
}

fn browse(mount_ref: u16) -> MountIntent {
    MountIntent {
        mount_ref,
        action: MountAction::Browse,
        revision: 0,
        operation: [0; 16],
    }
}

fn mount_ref(catalog: &Catalog, key: &str) -> u16 {
    catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key,
        })
        .unwrap()
}

async fn preview(runtime: &DatabaseConfig, catalog: Catalog) -> RunningServer {
    let local = "127.0.0.1:0".parse().unwrap();
    let settings = ServerConfig::new(local, local, false, None)
        .unwrap()
        .with_preview();
    start(settings, runtime, catalog).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c011_c016_preview_mount_customization_survives_sessions_and_evolution() {
    let migrator_url =
        env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").expect("disposable PostgreSQL required");
    let runtime_url =
        env::var("TBG_ORIGINS_TEST_RUNTIME_URL").expect("disposable PostgreSQL required");
    let migrator = DatabaseConfig::parse_test(&migrator_url, DatabasePurpose::Migrate).unwrap();
    let runtime = DatabaseConfig::parse_test(&runtime_url, DatabasePurpose::Runtime).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = load_catalog(&root).unwrap();
    Database::migrate(&migrator, &catalog).await.unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let (mut admin, connection) = tokio_postgres::connect(&migrator_url, NoTls).await.unwrap();
    tokio::spawn(connection);
    let issuer = Database::open(&runtime, &catalog).await.unwrap();
    let actor = Player::create(&issuer, &admin, 1530).await;
    let witness = Player::create(&issuer, &admin, 1860).await;
    let (raptor_tack, carno_tack) = actor.seed(&mut admin).await;
    drop(issuer);

    let raptor = mount_ref(&catalog, "starter-mount");
    let carno = mount_ref(&catalog, "carnotaurus-forest");
    let first_evolution = &catalog.mount().evolution()[0];
    let adult = mount_ref(&catalog, first_evolution.key());
    let adult_xp = i64::from(first_evolution.experience());
    let digest = catalog.digest();

    let server = preview(&runtime, load_catalog(&root).unwrap()).await;
    let mut owner = Bot::join(server.gameplay_addr, &actor, digest).await;
    let mut observer = Bot::join(server.gameplay_addr, &witness, digest).await;
    let before = owner.self_form(raptor).await;
    let starting = owner.command(browse(raptor)).await;
    assert_eq!(
        (starting.status, starting.style.revision),
        (MountResult::Ready, 1)
    );
    assert!(
        starting
            .items
            .iter()
            .any(|item| item.definition == 4 && item.instance == raptor_tack)
    );
    assert!(observer.command(browse(raptor)).await.items.is_empty());

    let incompatible = owner
        .command(operation(
            raptor,
            1,
            MountAction::Equip {
                instance: carno_tack,
                definition: 2,
            },
        ))
        .await;
    assert_eq!(incompatible.status, MountResult::Incompatible);
    let blocked = owner
        .command(operation(raptor, 1, MountAction::ApplySkin(1)))
        .await;
    assert_eq!(blocked.status, MountResult::SkinLocked);

    let saddle = owner
        .command(operation(
            raptor,
            1,
            MountAction::Equip {
                instance: raptor_tack,
                definition: 4,
            },
        ))
        .await;
    assert_eq!(
        (saddle.status, saddle.style.saddle, saddle.style.revision),
        (MountResult::Applied, 4, 2)
    );
    observer.projected_style(owner.begin, saddle.style).await;

    let unlock = owner
        .command(operation(raptor, 2, MountAction::UnlockSkin(1)))
        .await;
    assert_eq!(unlock.status, MountResult::Applied);
    assert!(
        unlock
            .skins
            .iter()
            .any(|skin| skin.definition == 1 && skin.unlocked && !skin.has_token)
    );
    let apply = operation(raptor, 2, MountAction::ApplySkin(1));
    let dressed = owner.command(apply).await;
    assert_eq!(
        (dressed.status, dressed.style.skin, dressed.style.revision),
        (MountResult::Applied, 1, 3)
    );
    observer.projected_style(owner.begin, dressed.style).await;
    let replay = owner.command(apply).await;
    assert_eq!(
        (replay.status, replay.style),
        (MountResult::Applied, dressed.style)
    );

    owner.select(carno).await;
    owner.self_form(carno).await;
    let tacked_carno = owner
        .command(operation(
            carno,
            1,
            MountAction::Equip {
                instance: carno_tack,
                definition: 2,
            },
        ))
        .await;
    assert_eq!(
        (
            tacked_carno.status,
            tacked_carno.style.skin,
            tacked_carno.style.saddle
        ),
        (MountResult::Applied, 0, 2)
    );
    observer
        .projected_style(owner.begin, tacked_carno.style)
        .await;

    owner.select(raptor).await;
    owner.self_form(raptor).await;
    observer.projected_style(owner.begin, dressed.style).await;
    assert_eq!(owner.command(browse(raptor)).await.style, dressed.style);
    println!(
        "Two Preview sessions observed Raptor saddle 4 and skin 1, then Carnotaurus saddle 2. Invalid gear and a locked skin were rejected. The replay retained revision {}.",
        dressed.style.revision
    );
    drop((owner, observer));
    assert!(server.shutdown().await.unwrap().clean);

    // Seed the existing earned-XP row to exercise the next form at fresh admission.
    admin.execute(
        "INSERT INTO tbg_origins.mount_experience (world_id,character_id,mount_content_id,experience)
         VALUES(1,$1,'starter-mount',$2)
         ON CONFLICT (world_id,character_id,mount_content_id) DO UPDATE SET experience=excluded.experience",
        &[&actor.id, &adult_xp],
    ).await.unwrap();
    let restarted = preview(&runtime, catalog).await;
    let mut owner = Bot::join(restarted.gameplay_addr, &actor, digest).await;
    let mut observer = Bot::join(restarted.gameplay_addr, &witness, digest).await;
    let adult_view = owner.self_form(adult).await;
    assert_eq!(owner.command(browse(raptor)).await.style, dressed.style);
    assert_eq!(owner.command(browse(carno)).await.style, tacked_carno.style);
    observer.projected_style(owner.begin, dressed.style).await;
    println!(
        "Restart restored both mounts. Seeding {} XP restored the evolved Raptor with saddle 4 and skin 1. Server tick samples {} and {}.",
        adult_xp, before.server_tick, adult_view.server_tick
    );
    drop((owner, observer));
    assert!(restarted.shutdown().await.unwrap().clean);
}
