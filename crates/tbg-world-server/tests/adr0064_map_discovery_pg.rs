//! ADR-0064 authoritative map discovery and Explorer City survey chart purchases on disposable
//! PostgreSQL through the real server and wire client (`C005`, `C015`, `C016`):
//! - Login reveals the authoritative survey circle and persists it across restart.
//! - Buying a chart away from Joana (`explorer_lodge`) is rejected.
//! - Buying a regional chart with resources (`wood` + `plant_fiber`) deducts exact goods atomically,
//!   records an immutable receipt, replays idempotently at the same revision, rejects conflicts, and
//!   persists across restart.
//! - Buying a regional chart with Tupi Coins (`ChartPayment::Coins`) debits via `monetary::fee`,
//!   returns the updated live wallet balance, rejects duplicate purchases (`AlreadyOwned`), and
//!   refuses when funds are insufficient (`InsufficientFunds`).
//! Run with:
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test adr0064_map_discovery_pg -- --ignored --test-threads=1`

mod city_support;

use std::time::Duration;

use city_support::*;
use tbg_world_core::DISCOVERY_RADIUS_CM;
use tbg_world_protocol::{
    ChartPayment, DiscoveryAction, DiscoveryResult, DiscoveryView, IntentKind, ResultCode,
};
use tbg_world_server::{load_catalog, persistence::Database};
use tokio::time::timeout;

async fn discovery_until(
    client: &mut WireClient,
    want: impl Fn(&DiscoveryView) -> bool,
) -> DiscoveryView {
    timeout(Duration::from_secs(20), async {
        loop {
            if let Some(view) = client.discovery.as_ref().filter(|v| want(v)) {
                return view.clone();
            }
            client.drain(Duration::from_millis(150)).await;
        }
    })
    .await
    .expect("authority pushed matching DiscoveryView")
}

async fn bag_qty(fx: &Fixture, who: i64, item: &str) -> i64 {
    fx.sql
        .query_one(
            "SELECT COALESCE(sum(quantity), 0)::bigint FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND item_id = $2",
            &[&who, &item],
        )
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn adr0064_c015_c016_walked_fog_and_durable_chart_purchases() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let lodge = place(&catalog, "explorer-lodge");
    let stable = place(&catalog, "mount-stable");
    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let tok = token();
    let who = number(
        issuer
            .issue_credential(&tok, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    drop(issuer);

    // Start at the stable (away from Joana's Cartographer counter) with resources + 80 TC.
    fx.place(who, stable).await;
    fx.give(who, &[("wood", 20), ("plant_fiber", 15)]).await;
    fx.reward(who, 80, "adr0064-seed-wallet").await;

    // 1. Initial login reveals walked cells around spawn in Explorer City, none in Outer Forest.
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok, &catalog).await;
    let first = discovery_until(&mut alice, |v| {
        v.regions
            .iter()
            .find(|r| r.region_id == 1)
            .is_some_and(|r| r.visited_bits.iter().any(|&b| b != 0))
    })
    .await;
    assert_eq!(first.result, DiscoveryResult::Ready);
    assert_eq!(first.revision, 1);
    assert_eq!(first.reveal_radius_cm, DISCOVERY_RADIUS_CM as u16);
    let forest = first.regions.iter().find(|r| r.region_id == 2).unwrap();
    assert!(!forest.charted);
    assert!(forest.visited_bits.iter().all(|&b| b == 0));

    // 2. Trying to buy a chart while standing at the stable (not explorer_lodge) is rejected.
    let (code, _) = alice
        .request(IntentKind::Discovery {
            revision: 1,
            action: DiscoveryAction::BuyChart {
                region_id: 2,
                payment: ChartPayment::Resources,
            },
        })
        .await;
    assert_eq!(
        code,
        ResultCode::RuleRejected,
        "must stand at explorer_lodge"
    );

    // 3. Restart at explorer_lodge: walked discovery survived clean shutdown (C015).
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);
    fx.place(who, lodge).await;
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok, &catalog).await;
    let at_lodge = discovery_until(&mut alice, |v| {
        v.regions
            .iter()
            .find(|r| r.region_id == 1)
            .is_some_and(|r| r.visited_bits.iter().any(|&b| b != 0))
    })
    .await;
    assert_eq!(at_lodge.revision, 1);

    // 4. Buy Outer Forest (region 2) chart with resources (15 wood + 10 plant_fiber).
    let (code, _) = alice
        .request(IntentKind::Discovery {
            revision: 1,
            action: DiscoveryAction::BuyChart {
                region_id: 2,
                payment: ChartPayment::Resources,
            },
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let bought_res = discovery_until(&mut alice, |v| v.revision == 2).await;
    assert_eq!(bought_res.result, DiscoveryResult::Applied);
    assert!(
        bought_res
            .regions
            .iter()
            .find(|r| r.region_id == 2)
            .unwrap()
            .charted
    );
    assert_eq!(bag_qty(&fx, who, "wood").await, 5, "20 - 15 wood");
    assert_eq!(bag_qty(&fx, who, "plant_fiber").await, 5, "15 - 10 fiber");

    // 5. Idempotent replay at revision 1 returns Applied without charging again (C016-I02).
    alice.discovery = None;
    let (code, _) = alice
        .request(IntentKind::Discovery {
            revision: 1,
            action: DiscoveryAction::BuyChart {
                region_id: 2,
                payment: ChartPayment::Resources,
            },
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let replay = discovery_until(&mut alice, |_| true).await;
    assert_eq!(replay.result, DiscoveryResult::Applied);
    assert_eq!(bag_qty(&fx, who, "wood").await, 5, "no double charge");

    // Conflicting payload at revision 1 returns Conflict.
    alice.discovery = None;
    let (code, _) = alice
        .request(IntentKind::Discovery {
            revision: 1,
            action: DiscoveryAction::BuyChart {
                region_id: 3,
                payment: ChartPayment::Coins,
            },
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let conflict = discovery_until(&mut alice, |_| true).await;
    assert_eq!(conflict.result, DiscoveryResult::Conflict);

    // 6. Buy River Basin (region 3) chart with 65 Tupi Coins (80 -> 15 TC).
    alice.discovery = None;
    let (code, _) = alice
        .request(IntentKind::Discovery {
            revision: 2,
            action: DiscoveryAction::BuyChart {
                region_id: 3,
                payment: ChartPayment::Coins,
            },
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let bought_tc = discovery_until(&mut alice, |v| v.revision == 3).await;
    assert_eq!(bought_tc.result, DiscoveryResult::Applied);
    assert_eq!(bought_tc.wallet_balance, Some(15));
    assert!(
        bought_tc
            .regions
            .iter()
            .find(|r| r.region_id == 3)
            .unwrap()
            .charted
    );

    // 7. Buying River Basin again returns AlreadyOwned; buying Ancient Highlands (95 TC) with 15 TC returns InsufficientFunds.
    alice.discovery = None;
    let (code, _) = alice
        .request(IntentKind::Discovery {
            revision: 3,
            action: DiscoveryAction::BuyChart {
                region_id: 3,
                payment: ChartPayment::Coins,
            },
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let dup = discovery_until(&mut alice, |_| true).await;
    assert_eq!(dup.result, DiscoveryResult::AlreadyOwned);

    alice.discovery = None;
    let (code, _) = alice
        .request(IntentKind::Discovery {
            revision: 3,
            action: DiscoveryAction::BuyChart {
                region_id: 4,
                payment: ChartPayment::Coins,
            },
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let poor = discovery_until(&mut alice, |_| true).await;
    assert_eq!(poor.result, DiscoveryResult::InsufficientFunds);

    // 8. Charted flags and revision survive full server restart.
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok, &catalog).await;
    let restored = discovery_until(&mut alice, |v| v.revision == 3).await;
    assert!(
        restored
            .regions
            .iter()
            .find(|r| r.region_id == 2)
            .unwrap()
            .charted
    );
    assert!(
        restored
            .regions
            .iter()
            .find(|r| r.region_id == 3)
            .unwrap()
            .charted
    );
    assert!(
        !restored
            .regions
            .iter()
            .find(|r| r.region_id == 4)
            .unwrap()
            .charted
    );
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);
}
