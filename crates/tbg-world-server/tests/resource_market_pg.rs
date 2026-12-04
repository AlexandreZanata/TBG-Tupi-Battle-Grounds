//! ECO02 Resource Market on disposable PostgreSQL through the real authority and two wire
//! clients: sell what was hunted, buy, barter, replay and conflicts, a changed quote, missing
//! coins, items and space, a merchant without funds, the last unit, a bank round trip,
//! reconnection, out-of-reach refusal and reconciliation of coins and goods. Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test resource_market_pg -- --ignored`.

mod city_support;

use city_support::*;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::pg_store::monetary::{self, Operation, reconcile};
use tbg_world_protocol::{
    IntentKind, MarketAction, MarketResult, MarketView, ResultCode, VaultAction, VaultResult,
};
use tbg_world_server::{load_catalog, persistence::Database};

fn offer(view: &MarketView, item: &str) -> u8 {
    view.offers.iter().position(|o| o.item_id == item).unwrap() as u8
}

fn owned(view: &MarketView, item: &str) -> (u16, u16) {
    let o = &view.offers[usize::from(offer(view, item))];
    (o.owned, o.stock)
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
    let bruno = WireClient::enter(address, token_b, &catalog).await;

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
        ("resource_trader", 2, 1, 0, 5_000)
    );
    assert_eq!(owned(&view, "wood"), (10, 40));
    let wood = offer(&view, "wood");

    // Sell the hunted wood at the quoted price: goods to the stock, coins from the treasury.
    let sell = MarketAction::Sell {
        offer: wood,
        quantity: 10,
        unit_price: 2,
    };
    let view = alice.market(1, 2, sell).await;
    assert_eq!(view.result, MarketResult::Applied);
    assert_eq!((view.wallet, view.treasury, view.revision), (20, 4_980, 2));
    assert_eq!(owned(&view, "wood"), (0, 50));
    assert_eq!(
        view.receipt.as_ref().map(|r| (r.revision, r.coins)),
        Some((1, 20))
    );

    // A lost reply or a double click repeats the same revision: the receipt, paid once.
    let view = alice.market(1, 2, sell).await;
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
        alice.market(1, 2, other).await.result,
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
        alice.market(2, 2, stale).await.result,
        MarketResult::OfferChanged
    );
    let hide = MarketAction::Buy {
        offer: offer(&view, "toxodon_hide"),
        quantity: 1,
        unit_price: 22,
    };
    let view = alice.market(2, 2, hide).await;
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
    let view = alice.market(2, 2, buy).await;
    assert_eq!(
        (view.result, view.wallet, view.treasury),
        (MarketResult::Applied, 5, 4_995)
    );
    assert_eq!(owned(&view, "plant_fiber"), (3, 37));

    // Barter three pelts for a toxodon hide: both sides settle, no coins move.
    let barter = MarketAction::Barter { offer: 2, times: 1 };
    let view = alice.market(3, 2, barter).await;
    assert_eq!((view.result, view.wallet), (MarketResult::Applied, 5));
    assert_eq!(owned(&view, "capybara_pelt"), (0, 23));
    assert_eq!(owned(&view, "toxodon_hide"), (1, 9));
    let missing = MarketAction::Sell {
        offer: wood,
        quantity: 5,
        unit_price: 2,
    };
    assert_eq!(
        alice.market(4, 2, missing).await.result,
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
    let view = alice.market(4, 2, sell_hide).await;
    assert_eq!((view.result, view.wallet), (MarketResult::Applied, 14));

    // Two players race for the last fossil: exactly one purchase, the other a fresh quote.
    fx.reward(a, 200, "eco02:a").await;
    fx.reward(b, 200, "eco02:b").await;
    let fossil = MarketAction::Buy {
        offer: offer(&view, "rare_fossil"),
        quantity: 1,
        unit_price: 135,
    };
    let (left, right) = tokio::join!(alice.market(5, 2, fossil), bruno.market(1, 2, fossil));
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
    let view = bruno.market(revision, 2, bones).await;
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
    let view = bruno.market(revision, 2, wood_buy).await;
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
    // Other counters' merchants (the Botica's, ECO06) share the report: pick this one's.
    let flows = report["merchants"]
        .as_array()
        .and_then(|all| all.iter().find(|m| m["merchant"] == "resource_trader"))
        .map(|m| &m["refused"])
        .unwrap();
    assert!(flows.as_array().is_some_and(|r| r.len() >= 6), "{report:#}");
    eprintln!("{report:#}");
    drop(bruno);
    assert!(server.shutdown().await.unwrap().clean);
}
