//! True parallel PostgreSQL concurrency tests: 10-buyer market race, opposing A<->B transfers, double trade commit (`BE013-I01`, `BE25` F3).

use std::sync::Arc;

use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::pg_store::begin_guarded_tx;
use tbg_world_backend::pg_store::commerce::{
    commit_trade_session_tx, market_buy_listing_tx, market_list_instance_tx,
    mint_instance_to_inventory_tx,
};
use tbg_world_backend::pg_store::wallet::{reconcile_sql, transfer_between_characters_tx};
use tokio::sync::Barrier;

use crate::support::{create_funded_character, runtime_store};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ten_concurrent_buyers_race_for_one_market_listing_with_zero_duplication() {
    let store = runtime_store().await;
    let (_, seller) = create_funded_character(&store, "f3_mkt_seller", "Seller", 0, 10_000).await;

    let listing_id = {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let (bow, _) = mint_instance_to_inventory_tx(
            &tx,
            1,
            seller,
            "besta_tupi",
            120,
            false,
            Uuid128::random_v4().unwrap(),
            "test_mint",
        )
        .await
        .unwrap();
        let listing = market_list_instance_tx(
            &tx,
            1,
            seller,
            bow,
            100,
            3_600_000,
            Uuid128::random_v4().unwrap(),
            10_010,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        listing
    };

    let mut buyers = Vec::new();
    for i in 0..10 {
        let (_, buyer) = create_funded_character(
            &store,
            &format!("f3_buyer_{i}"),
            &format!("Buyer{i}"),
            500,
            10_020,
        )
        .await;
        buyers.push(buyer);
    }

    let barrier = Arc::new(Barrier::new(10));
    let mut handles = Vec::new();
    for buyer in buyers {
        let s = store.clone();
        let b = Arc::clone(&barrier);
        handles.push(tokio::spawn(async move {
            b.wait().await;
            let mut conn = s.acquire().await.unwrap();
            let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
            let res = market_buy_listing_tx(
                &tx,
                1,
                buyer,
                listing_id,
                500,
                Uuid128::random_v4().unwrap(),
                10_050,
            )
            .await;
            match res {
                Ok(price) => {
                    tx.commit().await.unwrap();
                    Ok(price)
                }
                Err(e) => Err(e),
            }
        }));
    }

    let mut winners = 0usize;
    for h in handles {
        if h.await.unwrap().is_ok() {
            winners += 1;
        }
    }
    assert_eq!(winners, 1, "strictly one of 10 concurrent buyers may win");

    let conn = store.acquire().await.unwrap();
    let seller_avail: i64 = conn
        .client()
        .query_one(
            "SELECT available FROM tbg_origins.wallet_accounts WHERE world_id = 1 AND character_id = $1",
            &[&(seller as i64)],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(seller_avail, 95, "seller receives 100 - 5% fee = 95");
    reconcile_sql(conn.client(), 1).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn opposing_parallel_transfers_and_double_trade_commit_are_deadlock_and_double_spend_free() {
    let store = runtime_store().await;
    let (_, char_a) = create_funded_character(&store, "f3_pair_a", "PairA", 1_000, 20_000).await;
    let (_, char_b) = create_funded_character(&store, "f3_pair_b", "PairB", 1_000, 20_000).await;

    // 10 opposing A -> B and B -> A transfers simultaneously (canonical lock order prevents deadlock).
    let barrier = Arc::new(Barrier::new(10));
    let mut handles = Vec::new();
    for i in 0..10 {
        let s = store.clone();
        let b = Arc::clone(&barrier);
        let (from, to) = if i % 2 == 0 {
            (char_a, char_b)
        } else {
            (char_b, char_a)
        };
        handles.push(tokio::spawn(async move {
            b.wait().await;
            let mut conn = s.acquire().await.unwrap();
            let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
            transfer_between_characters_tx(
                &tx,
                1,
                from,
                to,
                10,
                "p2p_transfer",
                Uuid128::random_v4().unwrap(),
                20_050,
            )
            .await
            .unwrap();
            tx.commit().await.unwrap();
        }));
    }
    for h in handles {
        h.await.unwrap();
    }

    // Both characters sent 5*10 = 50 and received 5*10 = 50 -> exact conservation at 1_000 each.
    {
        let conn = store.acquire().await.unwrap();
        let sum: i64 = conn
            .client()
            .query_one(
                "SELECT SUM(available)::bigint FROM tbg_origins.wallet_accounts
                 WHERE world_id = 1 AND character_id = ANY($1)",
                &[&vec![char_a as i64, char_b as i64]],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(sum, 2_000);
    }

    // Simultaneous double trade commit on the same trade_id: strictly 1 succeeds.
    let trade_id = Uuid128::random_v4().unwrap();
    let trade_barrier = Arc::new(Barrier::new(2));
    let mut trade_handles = Vec::new();
    for _ in 0..2 {
        let s = store.clone();
        let b = Arc::clone(&trade_barrier);
        trade_handles.push(tokio::spawn(async move {
            b.wait().await;
            let mut conn = s.acquire().await.unwrap();
            let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
            let res = commit_trade_session_tx(
                &tx,
                1,
                trade_id,
                "capital",
                char_a,
                char_b,
                150,
                50,
                Uuid128::random_v4().unwrap(),
                20_100,
            )
            .await;
            match res {
                Ok(()) => {
                    tx.commit().await.unwrap();
                    true
                }
                Err(_) => false,
            }
        }));
    }
    let committed: usize = futures_join_bools(trade_handles).await;
    assert_eq!(
        committed, 1,
        "at most one concurrent trade commit may succeed"
    );

    let conn = store.acquire().await.unwrap();
    reconcile_sql(conn.client(), 1).await.unwrap();
}

async fn futures_join_bools(handles: Vec<tokio::task::JoinHandle<bool>>) -> usize {
    let mut count = 0;
    for h in handles {
        if h.await.unwrap() {
            count += 1;
        }
    }
    count
}
