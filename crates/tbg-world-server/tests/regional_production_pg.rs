//! ECO07 regional production on disposable PostgreSQL through the real authority and two wire
//! clients at the Frontier Tannery (ADR-0050): stock refills with elapsed database time up to
//! its production capacity, consumption drains toward zero, two simultaneous buyers never
//! refill twice, production continues across a restart, and supply orders pay coins from the
//! treasury and goods from the shelf once per revision, within the per-character and per-cycle
//! limits. Coins and goods reconcile at the end. Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test regional_production_pg -- --ignored --test-threads=1`.

mod city_support;

use city_support::*;
use tbg_world_backend::pg_store::monetary::reconcile;
use tbg_world_protocol::{MarketAction, MarketResult, MarketView};
use tbg_world_server::{load_catalog, persistence::Database};

const TANNER: &str = "frontier_tanner";

fn offer(view: &MarketView, item: &str) -> u8 {
    view.offers.iter().position(|o| o.item_id == item).unwrap() as u8
}

fn shelf(view: &MarketView, item: &str) -> (u16, u16) {
    let o = &view.offers[usize::from(offer(view, item))];
    (o.owned, o.stock)
}

fn order(view: &MarketView, request: &str) -> u8 {
    view.orders
        .iter()
        .position(|o| o.request.item_id == request)
        .unwrap() as u8
}

/// Move a row's production clock back, as if `hours` had passed since it was last settled.
async fn age(fx: &Fixture, item: &str, hours: i32) {
    let moved = fx
        .sql
        .execute(
            "UPDATE tbg_origins.npc_shop_stock
             SET produced_at = produced_at - make_interval(hours => $3)
             WHERE world_id = 1 AND shop_id = $1 AND item_id = $2",
            &[&TANNER, &item, &hours],
        )
        .await
        .unwrap();
    assert_eq!(moved, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn eco07_establishment_produces_on_demand_and_pays_orders_once() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let tannery = place(&catalog, "city-frontier-tannery");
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
    fx.place(a, tannery).await;
    fx.place(b, tannery).await;
    fx.give(a, &[("limestone", 54), ("tree_bark", 20)]).await;
    fx.give(b, &[("basalt_block", 8)]).await;
    fx.reward(a, 400, "eco07:a").await;
    fx.reward(b, 50, "eco07:b").await;
    let mut server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;

    // The counter shows each good's production rate and the establishment's orders.
    let view = alice.market(0, 0, MarketAction::Inspect).await;
    assert_eq!(
        (view.merchant.as_str(), view.prices, view.treasury),
        (TANNER, 1, 3_000)
    );
    let strips = &view.offers[usize::from(offer(&view, "leather_strips"))];
    assert_eq!(
        (strips.stock, strips.per_hour, strips.capacity),
        (40, 30, 160)
    );
    assert_eq!(
        view.offers[usize::from(offer(&view, "tree_bark"))].per_hour,
        -30
    );
    assert_eq!(view.orders.len(), 4);

    // Empty the shelf, then let two hours pass: 30 per hour, settled on demand.
    let buy_all = MarketAction::Buy {
        offer: offer(&view, "leather_strips"),
        quantity: 40,
        unit_price: 8,
    };
    let view = alice.market(view.revision, 1, buy_all).await;
    assert_eq!((view.result, view.wallet), (MarketResult::Applied, 80));
    assert_eq!(shelf(&view, "leather_strips"), (40, 0));
    age(&fx, "leather_strips", 2).await;
    let view = alice.market(0, 0, MarketAction::Inspect).await;
    assert_eq!(shelf(&view, "leather_strips").1, 60);
    // Production refills only up to its capacity, never to the shelf maximum of 300.
    age(&fx, "leather_strips", 100).await;
    let revision_a = view.revision;
    let view = alice.market(0, 0, MarketAction::Inspect).await;
    assert_eq!(shelf(&view, "leather_strips").1, 160);

    // Two buyers at once settle the same elapsed time once: 160 - 2, not 160 + 160 - 2.
    let one = MarketAction::Buy {
        offer: offer(&view, "leather_strips"),
        quantity: 1,
        unit_price: 8,
    };
    let revision_b = bruno.market(0, 0, MarketAction::Inspect).await.revision;
    let (left, right) = tokio::join!(
        alice.market(revision_a, 1, one),
        bruno.market(revision_b, 1, one)
    );
    assert_eq!(
        (left.result, right.result),
        (MarketResult::Applied, MarketResult::Applied)
    );
    let view = alice.market(0, 0, MarketAction::Inspect).await;
    assert_eq!(shelf(&view, "leather_strips").1, 158);
    // A clock in the future produces nothing yet: the strips stay exact for the rest of the test.
    age(&fx, "leather_strips", -1).await;

    // Consumption: the tanner buys bark and works through 30 an hour, never below zero.
    let bark = MarketAction::Sell {
        offer: offer(&view, "tree_bark"),
        quantity: 20,
        unit_price: 1,
    };
    let view = alice.market(view.revision, 1, bark).await;
    assert_eq!(view.result, MarketResult::Applied);
    assert_eq!(shelf(&view, "tree_bark"), (0, 20));
    age(&fx, "tree_bark", 1).await;
    let view = alice.market(0, 0, MarketAction::Inspect).await;
    assert_eq!(shelf(&view, "tree_bark").1, 0);

    // Production persists across a restart and keeps its clock: two hours of reinforced
    // leather at 4 an hour are there after it, on top of the 5 seeded.
    age(&fx, "reinforced_leather", 2).await;
    drop((alice, bruno));
    server = restart(server, &fx, &[(a, tannery), (b, tannery)]).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;
    let view = alice.market(0, 0, MarketAction::Inspect).await;
    assert_eq!(shelf(&view, "reinforced_leather").1, 13);
    assert_eq!(shelf(&view, "leather_strips").1, 158);

    // An order takes the request and pays coins from the treasury and goods from the shelf.
    let liming = order(&view, "limestone");
    let deliver = MarketAction::Deliver {
        order: liming,
        lots: 2,
    };
    let view = alice.market(view.revision, 1, deliver).await;
    assert_eq!(view.result, MarketResult::Applied);
    // 400 - 320 - 8 for strips + 20 for bark + 2 × 10 for the lots; the treasury mirrors it.
    assert_eq!((view.wallet, view.treasury), (112, 3_296));
    let receipt = view.receipt.clone().unwrap();
    // The receipt names the request: 12 limestone handed over for 2 lots, 20 TC received.
    assert_eq!(
        (
            receipt.kind,
            receipt.item_id.as_str(),
            receipt.quantity,
            receipt.coins
        ),
        (4, "limestone", 12, 20)
    );
    assert_eq!(shelf(&view, "leather_strips"), (40 + 1 + 4, 158 - 4));
    let liming_view = &view.orders[usize::from(liming)];
    assert_eq!(
        (liming_view.mine, liming_view.lots_left, liming_view.owned),
        (2, 23, 42)
    );
    // A repeated revision replays the receipt and pays once.
    let replay = alice.market(view.revision - 1, 1, deliver).await;
    assert_eq!(
        (replay.result, replay.wallet),
        (MarketResult::Applied, view.wallet)
    );
    assert_eq!(replay.receipt.map(|r| r.revision), Some(receipt.revision));

    // Eight lots per character per cycle: seven more is refused, six more is accepted.
    let seven = MarketAction::Deliver {
        order: liming,
        lots: 7,
    };
    let refused = alice.market(view.revision, 1, seven).await;
    assert_eq!(refused.result, MarketResult::OrderLimit);
    assert_eq!(refused.wallet, view.wallet);
    let six = MarketAction::Deliver {
        order: liming,
        lots: 6,
    };
    let view = alice.market(view.revision, 1, six).await;
    assert_eq!(view.result, MarketResult::Applied);
    assert_eq!(view.orders[usize::from(liming)].mine, 8);

    // A cycle that other players already filled refuses further lots, whatever the player owns.
    let basalt = order(&view, "basalt_block");
    let revision_b = bruno.market(0, 0, MarketAction::Inspect).await.revision;
    let first = MarketAction::Deliver {
        order: basalt,
        lots: 1,
    };
    let bview = bruno.market(revision_b, 1, first).await;
    assert_eq!(bview.result, MarketResult::Applied);
    fx.sql
        .execute(
            "UPDATE tbg_origins.merchant_order_cycles SET delivered_lots = 10
             WHERE world_id = 1 AND merchant_id = $1 AND order_id = 'tannery_vat_basalt'",
            &[&TANNER],
        )
        .await
        .unwrap();
    let filled = bruno.market(bview.revision, 1, first).await;
    assert_eq!(filled.result, MarketResult::OrderFilled);
    assert_eq!(filled.orders[usize::from(basalt)].owned, 4);

    // Coins and goods reconcile: ledger, treasuries, wallets, every stock row and production.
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
    drop((alice, bruno));
    assert!(server.shutdown().await.unwrap().clean);
}
