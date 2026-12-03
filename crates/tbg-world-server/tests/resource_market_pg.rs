//! ECO02 Resource Market on disposable PostgreSQL through the real authority and two wire
//! clients: sell what was hunted, buy, barter, replay and conflicts, a changed quote, missing
//! coins, items and space, a merchant without funds, the last unit, a bank round trip,
//! reconnection, out-of-reach refusal and reconciliation of coins and goods. Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test resource_market_pg -- --ignored`.

use std::{env, net::SocketAddr, path::Path, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tbg_world_backend::{
    ids::Uuid128,
    monetary::TUPI_COINS,
    pg_store::monetary::{self, Coins, Issuance, Operation, reconcile},
};
use tbg_world_core::{CharacterId, Position, content::Catalog};
use tbg_world_protocol::{
    ClientMsg, Hello, Intent, IntentKind, MarketAction, MarketResult, MarketView, RegionBegin,
    ResultCode, ServerMsg, VaultAction, VaultResult, VaultView, decode_server, encode_client,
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

const DEADLINE: Duration = Duration::from_secs(10);
const LIFETIME: Duration = Duration::from_secs(120);
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn url(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("set {name} for the disposable fixture"))
}

fn content() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content"))
}

struct Fixture {
    migrator: DatabaseConfig,
    runtime: DatabaseConfig,
    sql: Client,
}

impl Fixture {
    async fn open(catalog: &Catalog) -> Self {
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
        Database::prepare_hunting(&migrator, content())
            .await
            .unwrap();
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

    async fn place(&self, who: i64, at: Position) {
        let moved = self
            .sql
            .execute(
                "UPDATE tbg_origins.character_locations SET x_cm = $2, z_cm = $3,
                     region_id = (SELECT region_id FROM tbg_origins.regions
                                  WHERE world_id = 1 AND region_content_id = 'capital')
                 WHERE world_id = 1 AND character_id = $1",
                &[&who, &at.x_cm, &at.z_cm],
            )
            .await
            .unwrap();
        assert_eq!(moved, 1);
    }

    /// The rows a ground-loot pickup leaves in the canonical bag.
    async fn give(&self, who: i64, goods: &[(&str, i32)]) {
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

    async fn wallet(&self, who: i64) -> i64 {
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
    async fn reward(&mut self, who: i64, amount: i64, event: &str) {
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

async fn serve(fx: &Fixture) -> RunningServer {
    let any = "127.0.0.1:0".parse().unwrap();
    let config = ServerConfig::new(any, any, true, None).unwrap();
    start(config, &fx.runtime, load_catalog(content()).unwrap())
        .await
        .unwrap()
}

/// Stop the authority (positions checkpoint), move characters in storage, start it again.
async fn restart(server: RunningServer, fx: &Fixture, moves: &[(i64, Position)]) -> RunningServer {
    assert!(server.shutdown().await.unwrap().clean);
    for (who, at) in moves {
        fx.place(*who, *at).await;
    }
    serve(fx).await
}

fn place(catalog: &Catalog, id: &str) -> Position {
    let capital = catalog.region("capital").unwrap();
    let p = capital.map_places().iter().find(|p| p.id == id).unwrap();
    Position::new(p.x_cm, p.z_cm)
}

fn token() -> [u8; 32] {
    let mut value = [0; 32];
    getrandom::fill(&mut value).unwrap();
    value
}

fn number(character: CharacterId) -> i64 {
    i64::try_from(character.get()).unwrap()
}

fn offer(view: &MarketView, item: &str) -> u8 {
    view.offers.iter().position(|o| o.item_id == item).unwrap() as u8
}

fn owned(view: &MarketView, item: &str) -> (u16, u16) {
    let o = &view.offers[usize::from(offer(view, item))];
    (o.owned, o.stock)
}

struct WireClient {
    socket: Socket,
    begin: RegionBegin,
    seq: u64,
}

impl WireClient {
    async fn enter(address: SocketAddr, token: [u8; 32], catalog: &Catalog) -> Self {
        let (mut socket, _) = connect_async(format!("ws://{address}/ws")).await.unwrap();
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
        }
    }

    async fn request(&mut self, kind: IntentKind) -> (ResultCode, Option<ServerMsg>) {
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
                    m @ (ServerMsg::Market(_) | ServerMsg::Vault(_)) => private = Some(m),
                    _ => {}
                }
            }
        })
        .await
        .expect("a terminal result for the request")
    }

    async fn market(&mut self, revision: u64, prices: u32, action: MarketAction) -> MarketView {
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

    async fn vault(&mut self, revision: u64, action: VaultAction) -> VaultView {
        match self.request(IntentKind::Vault { revision, action }).await {
            (_, Some(ServerMsg::Vault(view))) => view,
            other => panic!("expected a vault view, got {:?}", other.0),
        }
    }
}

async fn send(socket: &mut Socket, message: &ClientMsg) {
    socket
        .send(Message::Binary(encode_client(message).unwrap().into()))
        .await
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
                Some(Ok(_)) => {}
                other => panic!("socket closed: {other:?}"),
            }
        }
    })
    .await
    .expect("a server message")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn eco02_resource_market_trades_once_and_conserves_goods_and_coins() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let market = place(&catalog, "city-resource-market");
    let bank = place(&catalog, "outpost-vault");
    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let (token_a, token_b) = (token(), token());
    let a = number(
        issuer
            .issue_credential(&token_a, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    let b = number(
        issuer
            .issue_credential(&token_b, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    drop(issuer);
    fx.place(a, market).await;
    fx.place(b, market).await;
    fx.give(a, &[("wood", 10), ("capybara_pelt", 3)]).await;
    let mut server = serve(&fx).await;
    let mut address = server.gameplay_addr;
    let mut alice = WireClient::enter(address, token_a, &catalog).await;
    let mut bruno = WireClient::enter(address, token_b, &catalog).await;

    // The counter, its merchant and its seeded stock and treasury.
    let view = alice.market(0, 0, MarketAction::Inspect).await;
    assert_eq!(
        (
            view.merchant.as_str(),
            view.prices,
            view.revision,
            view.wallet,
            view.treasury
        ),
        ("resource_trader", 1, 1, 0, 5_000)
    );
    assert_eq!(owned(&view, "wood"), (10, 40));
    let wood = offer(&view, "wood");

    // Sell the hunted wood at the quoted price: goods to the stock, coins from the treasury.
    let sell = MarketAction::Sell {
        offer: wood,
        quantity: 10,
        unit_price: 2,
    };
    let view = alice.market(1, 1, sell).await;
    assert_eq!(view.result, MarketResult::Applied);
    assert_eq!((view.wallet, view.treasury, view.revision), (20, 4_980, 2));
    assert_eq!(owned(&view, "wood"), (0, 50));
    assert_eq!(
        view.receipt.as_ref().map(|r| (r.revision, r.coins)),
        Some((1, 20))
    );

    // A lost reply or a double click repeats the same revision: the receipt, paid once.
    let view = alice.market(1, 1, sell).await;
    assert_eq!(
        (view.result, view.wallet, view.revision),
        (MarketResult::Applied, 20, 2)
    );
    assert_eq!(view.receipt.as_ref().map(|r| r.revision), Some(1));
    // The same revision with other terms is refused.
    let other = MarketAction::Sell {
        offer: wood,
        quantity: 9,
        unit_price: 2,
    };
    assert_eq!(
        alice.market(1, 1, other).await.result,
        MarketResult::Conflict
    );

    // A quote that no longer matches is never filled at another price.
    let fiber = offer(&view, "plant_fiber");
    let stale = MarketAction::Buy {
        offer: fiber,
        quantity: 3,
        unit_price: 4,
    };
    assert_eq!(
        alice.market(2, 1, stale).await.result,
        MarketResult::OfferChanged
    );
    let hide = MarketAction::Buy {
        offer: offer(&view, "toxodon_hide"),
        quantity: 1,
        unit_price: 22,
    };
    let view = alice.market(2, 1, hide).await;
    assert_eq!(
        (view.result, view.wallet),
        (MarketResult::InsufficientFunds, 20)
    );

    // Buy from the shared stock with coins from the wallet only.
    let buy = MarketAction::Buy {
        offer: fiber,
        quantity: 3,
        unit_price: 5,
    };
    let view = alice.market(2, 1, buy).await;
    assert_eq!(
        (view.result, view.wallet, view.treasury),
        (MarketResult::Applied, 5, 4_995)
    );
    assert_eq!(owned(&view, "plant_fiber"), (3, 37));

    // Barter three pelts for a toxodon hide: both sides settle, no coins move.
    let barter = MarketAction::Barter { offer: 2, times: 1 };
    let view = alice.market(3, 1, barter).await;
    assert_eq!((view.result, view.wallet), (MarketResult::Applied, 5));
    assert_eq!(owned(&view, "capybara_pelt"), (0, 23));
    assert_eq!(owned(&view, "toxodon_hide"), (1, 9));
    let missing = MarketAction::Sell {
        offer: wood,
        quantity: 5,
        unit_price: 2,
    };
    assert_eq!(
        alice.market(4, 1, missing).await.result,
        MarketResult::MissingItems
    );

    // The same hide goes into the bank, comes back, and is sold: one canonical inventory.
    drop((alice, bruno));
    server = restart(server, &fx, &[(a, bank)]).await;
    address = server.gameplay_addr;
    let mut alice = WireClient::enter(address, token_a, &catalog).await;
    let vault = alice.vault(0, VaultAction::Inspect).await;
    let slot = vault
        .bag
        .iter()
        .find(|s| s.item_id == "toxodon_hide")
        .unwrap()
        .slot;
    let vault = alice
        .vault(vault.revision, VaultAction::DepositItem(slot))
        .await;
    assert_eq!(vault.result, VaultResult::Applied);
    let stored = vault
        .storage
        .iter()
        .find(|s| s.item_id == "toxodon_hide")
        .unwrap()
        .slot;
    let vault = alice
        .vault(vault.revision, VaultAction::WithdrawItem(stored))
        .await;
    assert_eq!(vault.result, VaultResult::Applied);
    assert!(vault.bag.iter().any(|s| s.item_id == "toxodon_hide"));
    drop(alice);
    server = restart(server, &fx, &[(a, market)]).await;
    address = server.gameplay_addr;
    let mut alice = WireClient::enter(address, token_a, &catalog).await;
    let mut bruno = WireClient::enter(address, token_b, &catalog).await;

    // After a restart: the revision, wallet and private history persisted.
    let view = alice.market(0, 0, MarketAction::History { page: 0 }).await;
    assert_eq!((view.revision, view.wallet), (4, 5));
    let kinds: Vec<_> = view.history.iter().map(|r| (r.revision, r.kind)).collect();
    assert_eq!(kinds, [(3, 3), (2, 1), (1, 2)]);
    let sell_hide = MarketAction::Sell {
        offer: offer(&view, "toxodon_hide"),
        quantity: 1,
        unit_price: 9,
    };
    let view = alice.market(4, 1, sell_hide).await;
    assert_eq!((view.result, view.wallet), (MarketResult::Applied, 14));

    // Two players race for the last fossil: exactly one purchase, the other a fresh quote.
    fx.reward(a, 200, "eco02:a").await;
    fx.reward(b, 200, "eco02:b").await;
    let fossil = MarketAction::Buy {
        offer: offer(&view, "rare_fossil"),
        quantity: 1,
        unit_price: 135,
    };
    let (left, right) = tokio::join!(alice.market(5, 1, fossil), bruno.market(1, 1, fossil));
    let mut results = [left.result, right.result];
    results.sort_by_key(|r| *r == MarketResult::Applied);
    assert_eq!(
        results,
        [MarketResult::InsufficientStock, MarketResult::Applied]
    );
    assert_eq!(
        owned(&left, "rare_fossil")
            .1
            .min(owned(&right, "rare_fossil").1),
        0
    );

    // A merchant without coins cannot buy, and the seller keeps the goods.
    let treasury = fx
        .sql
        .query_one(
            "SELECT treasury FROM tbg_origins.merchants WHERE merchant_id = 'resource_trader'",
            &[],
        )
        .await
        .unwrap()
        .get::<_, i64>(0);
    {
        let tx = fx.sql.transaction().await.unwrap();
        let drain = Operation {
            id: Uuid128::random_v4().unwrap(),
            kind: "eco02_fixture_drain",
            world: 1,
        };
        monetary::settle_with_merchant(&tx, drain, b, "resource_trader", -treasury)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    fx.give(b, &[("animal_bone", 2)]).await;
    let bones = MarketAction::Sell {
        offer: offer(&view, "animal_bone"),
        quantity: 2,
        unit_price: 3,
    };
    let revision = bruno.market(0, 0, MarketAction::Inspect).await.revision;
    let view = bruno.market(revision, 1, bones).await;
    assert_eq!(
        (view.result, view.treasury),
        (MarketResult::MerchantNoFunds, 0)
    );
    assert_eq!(owned(&view, "animal_bone").0, 2);

    // A full bag refuses a purchase without spending coins or stock.
    let coins = fx.wallet(b).await;
    for slot in 0..30 {
        fx.sql
            .execute(
                "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
                 VALUES (1, $1, $2, 'healing_herb', 30) ON CONFLICT DO NOTHING",
                &[&b, &(slot as i16)],
            )
            .await
            .unwrap();
    }
    let wood_buy = MarketAction::Buy {
        offer: wood,
        quantity: 1,
        unit_price: 6,
    };
    let view = bruno.market(revision, 1, wood_buy).await;
    assert_eq!(view.result, MarketResult::InventoryFull);
    assert_eq!((fx.wallet(b).await, owned(&view, "wood").1), (coins, 50));

    // Away from the counter, an open panel grants nothing.
    drop((alice, bruno));
    let spawn = catalog.region("capital").unwrap().default_spawn_position();
    server = restart(server, &fx, &[(b, spawn)]).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;
    let refused = bruno
        .request(IntentKind::Market {
            revision: 0,
            prices: 0,
            action: MarketAction::Inspect,
        })
        .await;
    assert_eq!(refused.0, ResultCode::RuleRejected);

    // Coins and goods reconcile: ledger, treasuries, wallets and every stock row.
    let ledger = reconcile(&fx.sql, 1).await.unwrap();
    assert!(ledger.clean(), "{ledger:?}");
    let report = Database::merchant_report(&fx.migrator, "1000 years")
        .await
        .unwrap();
    assert_eq!(
        report["divergences"]["stock_vs_history"],
        serde_json::json!([])
    );
    assert_eq!(
        report["divergences"]["treasury_vs_ledger"],
        serde_json::json!([])
    );
    let flows = &report["merchants"][0]["refused"];
    assert!(flows.as_array().is_some_and(|r| r.len() >= 6), "{report:#}");
    eprintln!("{report:#}");
    drop(bruno);
    assert!(server.shutdown().await.unwrap().clean);
}
