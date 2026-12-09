//! Shared harness for city-service contracts on disposable PostgreSQL: the release-path
//! fixture, placement in storage, authority restarts and a minimal wire client.
#![allow(dead_code)]

use std::{env, net::SocketAddr, path::Path, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tbg_world_backend::{
    ids::Uuid128,
    monetary::TUPI_COINS,
    pg_store::monetary::{self, Coins, Issuance, Operation},
};
use tbg_world_core::{CharacterId, Position, content::Catalog};
use tbg_world_protocol::{
    ArenaAction, ArenaView, ArsenalView, AttireNotice, ChronicleAction, ChronicleResult,
    ChroniclesView, ClientMsg, CraftAction, CraftView, DiscoveryView, GearAction, GearView, Hello,
    Intent, IntentKind, LifeAction, LifeView, MarketAction, MarketView, OutfitAction, OutfitView,
    RanchAction, RanchBoard, RanchView, RegionBegin, ResultCode, ServerDecoder, ServerMsg,
    StableView, VaultAction, VaultView, encode_client,
};
use tbg_world_server::{
    RunningServer, ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose, StorageError},
    start,
};
use tokio::{
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_postgres::{Client, NoTls};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

pub const DEADLINE: Duration = Duration::from_secs(10);
pub const LIFETIME: Duration = Duration::from_secs(120);
/// A WebSocket and the stream decoder its snapshots need: from wire 1.21 on a snapshot may be
/// a delta from the previous frame on the same stream (ADR-0048).
pub struct Socket {
    inner: WebSocketStream<MaybeTlsStream<TcpStream>>,
    decoder: ServerDecoder,
}

impl Socket {
    fn new(inner: WebSocketStream<MaybeTlsStream<TcpStream>>) -> Self {
        Self {
            inner,
            decoder: ServerDecoder::default(),
        }
    }
}

impl std::ops::Deref for Socket {
    type Target = WebSocketStream<MaybeTlsStream<TcpStream>>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl std::ops::DerefMut for Socket {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

pub fn url(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("set {name} for the disposable fixture"))
}

pub fn content() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content"))
}

pub struct Fixture {
    pub migrator: DatabaseConfig,
    pub runtime: DatabaseConfig,
    pub sql: Client,
}

impl Fixture {
    pub async fn open(catalog: &Catalog) -> Self {
        Self::open_from(catalog, content()).await
    }

    /// The release path over another content root (a test copy with mutated catalogs).
    pub async fn open_from(catalog: &Catalog, root: &Path) -> Self {
        let migrator = DatabaseConfig::parse_test(
            &url("TBG_ORIGINS_TEST_MIGRATOR_URL"),
            DatabasePurpose::Migrate,
        )
        .unwrap();
        let runtime = DatabaseConfig::parse_test(
            &url("TBG_ORIGINS_TEST_RUNTIME_URL"),
            DatabasePurpose::Runtime,
        )
        .unwrap();
        timeout(DEADLINE, async {
            loop {
                match Database::migrate(&migrator, catalog).await {
                    Err(StorageError::Busy) => sleep(Duration::from_millis(25)).await,
                    result => return result,
                }
            }
        })
        .await
        .unwrap()
        .unwrap();
        // The release path: backend schema, the Tupi Coins ledger and the merchant seed.
        Database::prepare_hunting(&migrator, root).await.unwrap();
        let (sql, connection) =
            tokio_postgres::connect(&url("TBG_ORIGINS_TEST_MIGRATOR_URL"), NoTls)
                .await
                .unwrap();
        tokio::spawn(connection);
        Self {
            migrator,
            runtime,
            sql,
        }
    }

    pub async fn place(&self, who: i64, at: Position) {
        self.place_in(who, "capital", at).await;
    }

    pub async fn place_in(&self, who: i64, region: &str, at: Position) {
        let moved = self
            .sql
            .execute(
                "UPDATE tbg_origins.character_locations SET x_cm = $2, z_cm = $3,
                     region_id = (SELECT region_id FROM tbg_origins.regions
                                  WHERE world_id = 1 AND region_content_id = $4)
                 WHERE world_id = 1 AND character_id = $1",
                &[&who, &at.x_cm, &at.z_cm, &region],
            )
            .await
            .unwrap();
        assert_eq!(moved, 1);
    }

    /// The rows a ground-loot pickup leaves in the canonical bag.
    pub async fn give(&self, who: i64, goods: &[(&str, i32)]) {
        for (item, quantity) in goods {
            self.sql
                .execute(
                    "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
                     SELECT 1, $1, COALESCE(max(slot_index) + 1, 0), $2, $3
                     FROM tbg_origins.inventory_slots WHERE world_id = 1 AND character_id = $1",
                    &[&who, item, quantity],
                )
                .await
                .unwrap();
        }
    }

    pub async fn wallet(&self, who: i64) -> i64 {
        self.sql
            .query_one(
                "SELECT available FROM tbg_origins.wallet_accounts WHERE world_id = 1 AND character_id = $1",
                &[&who],
            )
            .await
            .unwrap()
            .get(0)
    }

    /// Coins from an authorized source through the monetary core, as a hunt would pay them.
    pub async fn reward(&mut self, who: i64, amount: i64, event: &str) {
        let tx = self.sql.transaction().await.unwrap();
        let operation = Operation {
            id: Uuid128::random_v4().unwrap(),
            kind: "preview_reward",
            world: 1,
        };
        let issuance = Issuance {
            source: "creature_rewards",
            beneficiary: who,
            amount: Coins::new(amount).unwrap(),
            event_key: event,
            content_revision: 15,
            reason: "eco02 fixture hunt",
            budget: None,
        };
        monetary::mint(&tx, TUPI_COINS.as_ref().unwrap(), operation, &issuance)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
}

pub async fn serve(fx: &Fixture) -> RunningServer {
    serve_from(fx, content()).await
}

/// Starts the authority over `root`; the hunting catalogs follow `TBG_ORIGINS_CONTENT_DIR`,
/// which a caller with a mutated copy must point at the same root.
pub async fn serve_from(fx: &Fixture, root: &Path) -> RunningServer {
    let any = "127.0.0.1:0".parse().unwrap();
    let config = ServerConfig::new(any, any, true, None).unwrap();
    start(config, &fx.runtime, load_catalog(root).unwrap())
        .await
        .unwrap()
}

/// Stop the authority (positions checkpoint), move characters in storage, start it again.
pub async fn restart(
    server: RunningServer,
    fx: &Fixture,
    moves: &[(i64, Position)],
) -> RunningServer {
    assert!(server.shutdown().await.unwrap().clean);
    for (who, at) in moves {
        fx.place(*who, *at).await;
    }
    serve(fx).await
}

pub fn place(catalog: &Catalog, id: &str) -> Position {
    let capital = catalog.region("capital").unwrap();
    let p = capital.map_places().iter().find(|p| p.id == id).unwrap();
    Position::new(p.x_cm, p.z_cm)
}

pub fn token() -> [u8; 32] {
    let mut value = [0; 32];
    getrandom::fill(&mut value).unwrap();
    value
}

pub fn number(character: CharacterId) -> i64 {
    i64::try_from(character.get()).unwrap()
}

pub struct WireClient {
    pub socket: Socket,
    pub begin: RegionBegin,
    pub seq: u64,
    /// ECO04: the latest belt the authority pushed.
    pub arsenal: Option<ArsenalView>,
    /// ECO05: the latest stable ledger the authority pushed.
    pub stable: Option<StableView>,
    /// ECO06: the latest life view the authority pushed.
    pub life: Option<LifeView>,
    /// ADR-0052: the latest public ranch board the authority pushed.
    pub board: Option<RanchBoard>,
    /// ADR-0056: the latest outfit view, and every attire notice received.
    pub outfit: Option<OutfitView>,
    pub attires: Vec<AttireNotice>,
    /// ADR-0064: the latest map discovery view the authority pushed.
    pub discovery: Option<DiscoveryView>,
    /// ADR-0067: every Chronicles view the authority pushed, oldest first.
    pub chronicles: Vec<ChroniclesView>,
    /// ADR-0070: the latest arena view the authority pushed.
    pub arena: Option<ArenaView>,
}

impl WireClient {
    pub async fn enter(address: SocketAddr, token: [u8; 32], catalog: &Catalog) -> Self {
        let (socket, _) = connect_async(format!("ws://{address}/ws")).await.unwrap();
        let mut socket = Socket::new(socket);
        send(
            &mut socket,
            &ClientMsg::Hello(Hello {
                catalog_digest: catalog.digest().into(),
                dev_credential: token,
            }),
        )
        .await;
        let ServerMsg::Welcome(_) = receive(&mut socket).await else {
            panic!("expected Welcome")
        };
        let ServerMsg::RegionBegin(begin) = receive(&mut socket).await else {
            panic!("expected the initial region")
        };
        Self {
            socket,
            begin,
            seq: 0,
            arsenal: None,
            stable: None,
            life: None,
            board: None,
            outfit: None,
            attires: Vec::new(),
            discovery: None,
            chronicles: Vec::new(),
            arena: None,
        }
    }

    pub async fn request(&mut self, kind: IntentKind) -> (ResultCode, Option<ServerMsg>) {
        // Pushed outfit and discovery views answer only their matching requests.
        let outfit = matches!(kind, IntentKind::Outfit { .. });
        let discovery = matches!(kind, IntentKind::Discovery { .. });
        let arena = matches!(kind, IntentKind::Arena { .. });
        self.seq += 1;
        let seq = self.seq;
        let intent = Intent {
            client_seq: seq,
            region_epoch: self.begin.region_epoch,
            kind,
        };
        send(&mut self.socket, &ClientMsg::Intent(intent)).await;
        timeout(DEADLINE, async {
            let mut private = None;
            loop {
                match receive(&mut self.socket).await {
                    ServerMsg::IntentResult(r) if r.client_seq == seq => {
                        return (r.result_code, private);
                    }
                    m @ (ServerMsg::Market(_)
                    | ServerMsg::Vault(_)
                    | ServerMsg::Workshop(_)
                    | ServerMsg::Gear(_)
                    | ServerMsg::MountCustomization(_)
                    | ServerMsg::Ranch(_)) => private = Some(m),
                    ServerMsg::RanchBoard(board) => self.board = Some(board),
                    ServerMsg::Life(view) => {
                        self.life = Some(view.clone());
                        if private
                            .as_ref()
                            .is_none_or(|m| matches!(m, ServerMsg::Life(_)))
                        {
                            private = Some(ServerMsg::Life(view));
                        }
                    }
                    m @ ServerMsg::Wanted(_) => private = Some(m),
                    ServerMsg::Outfit(view) => {
                        self.outfit = Some(view.clone());
                        if outfit {
                            private = Some(ServerMsg::Outfit(view));
                        }
                    }
                    ServerMsg::Attire(notice) => self.attires.push(notice),
                    ServerMsg::Chronicles(view) => self.chronicles.push(view),
                    ServerMsg::Arena(view) => {
                        self.arena = Some(view.clone());
                        if arena {
                            private = Some(ServerMsg::Arena(view));
                        }
                    }
                    ServerMsg::Discovery(view) => {
                        self.discovery = Some(view.clone());
                        if discovery {
                            private = Some(ServerMsg::Discovery(view));
                        }
                    }
                    ServerMsg::RegionBegin(begin) => self.begin = begin,
                    ServerMsg::Arsenal(belt) => self.arsenal = Some(belt),
                    ServerMsg::Stable(view) => self.stable = Some(view),
                    _ => {}
                }
            }
        })
        .await
        .expect("a terminal result for the request")
    }

    pub async fn market(&mut self, revision: u64, prices: u32, action: MarketAction) -> MarketView {
        let kind = IntentKind::Market {
            revision,
            prices,
            action,
        };
        match self.request(kind).await {
            (_, Some(ServerMsg::Market(view))) => view,
            other => panic!("expected a market view, got {:?}", other.0),
        }
    }

    pub async fn craft(&mut self, revision: u64, catalog: u32, action: CraftAction) -> CraftView {
        let kind = IntentKind::Craft {
            revision,
            catalog,
            action,
        };
        match self.request(kind).await {
            (_, Some(ServerMsg::Workshop(view))) => view,
            other => panic!("expected a workshop view, got {:?}", other.0),
        }
    }

    /// ECO05: a gear request at Casa da Montaria.
    pub async fn gear(&mut self, revision: u64, action: GearAction) -> GearView {
        match self
            .request(IntentKind::MountGear { revision, action })
            .await
        {
            (_, Some(ServerMsg::Gear(view))) => view,
            other => panic!("expected a gear view, got {:?}", other.0),
        }
    }

    /// ADR-0056: an outfit request; the result code and the view answering it.
    pub async fn outfit(
        &mut self,
        revision: u64,
        action: OutfitAction,
    ) -> (ResultCode, OutfitView) {
        match self.request(IntentKind::Outfit { revision, action }).await {
            (code, Some(ServerMsg::Outfit(view))) => (code, view),
            other => panic!("expected an outfit view, got {:?}", other.0),
        }
    }

    /// ECO06: a life request; the view answering it.
    pub async fn life(&mut self, revision: u64, action: LifeAction) -> (ResultCode, LifeView) {
        match self.request(IntentKind::Life { revision, action }).await {
            (code, Some(ServerMsg::Life(view))) => (code, view),
            other => panic!("expected a life view, got {:?}", other.0),
        }
    }

    /// ADR-0070: one arena intent; the code and the view answering it.
    pub async fn arena_intent(&mut self, action: ArenaAction) -> (ResultCode, ArenaView) {
        match self.arena_answer(action).await {
            (code, Some(view)) => (code, view),
            (code, None) => panic!("expected an arena view, got {code:?}"),
        }
    }

    /// ADR-0070: one arena intent; the code and the view, if any (none outside an arena).
    pub async fn arena_answer(&mut self, action: ArenaAction) -> (ResultCode, Option<ArenaView>) {
        match self.request(IntentKind::Arena { action }).await {
            (code, Some(ServerMsg::Arena(view))) => (code, Some(view)),
            (code, _) => (code, None),
        }
    }

    /// ADR-0070: read pushes until the latest arena view satisfies `want`.
    pub async fn await_arena(&mut self, want: impl Fn(&ArenaView) -> bool) -> ArenaView {
        timeout(Duration::from_secs(30), async {
            loop {
                if let Some(view) = self.arena.as_ref().filter(|v| want(v)) {
                    return view.clone();
                }
                self.drain(Duration::from_millis(150)).await;
            }
        })
        .await
        .expect("the authority pushed a matching arena view")
    }

    /// Read what the authority pushes for a moment, keeping the latest life view and region.
    pub async fn drain(&mut self, window: Duration) {
        let _ = timeout(window, async {
            loop {
                match receive(&mut self.socket).await {
                    ServerMsg::Life(view) => self.life = Some(view),
                    ServerMsg::RanchBoard(board) => self.board = Some(board),
                    ServerMsg::Outfit(view) => self.outfit = Some(view),
                    ServerMsg::Attire(notice) => self.attires.push(notice),
                    ServerMsg::Discovery(view) => self.discovery = Some(view),
                    ServerMsg::Chronicles(view) => self.chronicles.push(view),
                    ServerMsg::Arena(view) => self.arena = Some(view),
                    ServerMsg::RegionBegin(begin) => self.begin = begin,
                    ServerMsg::Arsenal(belt) => self.arsenal = Some(belt),
                    ServerMsg::Stable(view) => self.stable = Some(view),
                    _ => {}
                }
            }
        })
        .await;
    }

    /// ADR-0067: one Chronicles intent; the code and the view answering it. Answers that wait
    /// for a commit arrive after the intent result, so this keeps reading until a view whose
    /// result is not a plain push (`Ready`), or a full view for `Inspect`.
    pub async fn chronicle(
        &mut self,
        revision: u64,
        action: ChronicleAction,
    ) -> (ResultCode, Option<ChroniclesView>) {
        let inspect = matches!(action, ChronicleAction::Inspect);
        let silent = matches!(
            action,
            ChronicleAction::Ui { .. } | ChronicleAction::Ack { .. }
        );
        let start = self.chronicles.len();
        let (code, _) = self
            .request(IntentKind::Chronicles { revision, action })
            .await;
        if code != ResultCode::Accepted || silent {
            return (code, None);
        }
        let answers = |v: &ChroniclesView| {
            if inspect {
                v.full
            } else {
                v.result != ChronicleResult::Ready
            }
        };
        let found = timeout(DEADLINE, async {
            loop {
                if let Some(view) = self.chronicles[start..].iter().find(|v| answers(v)) {
                    return view.clone();
                }
                match receive(&mut self.socket).await {
                    ServerMsg::Chronicles(view) => self.chronicles.push(view),
                    ServerMsg::RegionBegin(begin) => self.begin = begin,
                    ServerMsg::Life(view) => self.life = Some(view),
                    ServerMsg::Discovery(view) => self.discovery = Some(view),
                    _ => {}
                }
            }
        })
        .await
        .ok();
        (code, found)
    }

    /// Waits until the authority pushes a Chronicles view matching `wanted`.
    pub async fn await_chronicles(
        &mut self,
        wanted: impl Fn(&ChroniclesView) -> bool,
    ) -> Option<ChroniclesView> {
        let start = 0;
        timeout(DEADLINE, async {
            loop {
                if let Some(view) = self.chronicles[start..].iter().rev().find(|v| wanted(v)) {
                    return view.clone();
                }
                match receive(&mut self.socket).await {
                    ServerMsg::Chronicles(view) => self.chronicles.push(view),
                    ServerMsg::RegionBegin(begin) => self.begin = begin,
                    _ => {}
                }
            }
        })
        .await
        .ok()
    }

    /// The revision the next mutating Chronicles intent must name.
    pub fn chronicle_revision(&self) -> u64 {
        self.chronicles.last().map_or(1, |v| v.revision)
    }

    /// ADR-0052: a ranch request; the code and the buyer's private view answering it.
    pub async fn ranch(&mut self, revision: u64, action: RanchAction) -> (ResultCode, RanchView) {
        match self.request(IntentKind::Ranch { revision, action }).await {
            (code, Some(ServerMsg::Ranch(view))) => (code, view),
            other => panic!("expected a ranch view, got {:?}", other.0),
        }
    }

    pub async fn vault(&mut self, revision: u64, action: VaultAction) -> VaultView {
        match self.request(IntentKind::Vault { revision, action }).await {
            (_, Some(ServerMsg::Vault(view))) => view,
            other => panic!("expected a vault view, got {:?}", other.0),
        }
    }
}

pub async fn send(socket: &mut Socket, message: &ClientMsg) {
    socket
        .send(Message::Binary(encode_client(message).unwrap().into()))
        .await
        .unwrap();
}

pub async fn receive(socket: &mut Socket) -> ServerMsg {
    timeout(DEADLINE, async {
        loop {
            match socket.inner.next().await {
                Some(Ok(Message::Binary(frame))) => match socket.decoder.decode(&frame).unwrap() {
                    ServerMsg::Ping { nonce } => send(socket, &ClientMsg::Pong { nonce }).await,
                    // The climate sample is presentation data no city scenario waits for.
                    ServerMsg::ClimateSync(_) => {}
                    message => return message,
                },
                Some(Ok(_)) => {}
                other => panic!("socket closed: {other:?}"),
            }
        }
    })
    .await
    .expect("a server message")
}
