//! Real PostgreSQL outbox relay (`FOR UPDATE SKIP LOCKED`, backoff -> DeadLetter) and durable expiry sweepers (`BE25` F3).

use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::pg_store::begin_guarded_tx;
use tbg_world_backend::pg_store::commerce::{
    market_list_instance_tx, mint_instance_to_inventory_tx, send_mail_tx,
};
use tbg_world_backend::pg_store::outbox_sweepers::{
    prune_processed_outbox, relay_outbox_batch, sweep_expired_mail, sweep_expired_market_listings,
    sweep_expired_sessions, sweep_expired_trades,
};
use tbg_world_backend::pg_store::receipts::enqueue_durable_outbox;
use tbg_world_backend::pg_store::wallet::reconcile_sql;

use crate::support::{create_funded_character, runtime_store};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outbox_relay_and_durable_expiry_sweepers_preserve_sql_reconciliation() {
    let store = runtime_store().await;
    let (_, sender) = create_funded_character(&store, "f3_swp_sender", "Sender", 500, 40_000).await;
    let (_, recipient) =
        create_funded_character(&store, "f3_swp_recip", "Recip", 100, 40_000).await;

    // 1. Outbox relay: one event delivers cleanly, another fails 5 times -> DeadLetter.
    let ok_op = Uuid128::random_v4().unwrap();
    let dlq_op = Uuid128::random_v4().unwrap();
    {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        enqueue_durable_outbox(&tx, ok_op, "f3_ok_topic", &serde_json::json!({"ok": true}))
            .await
            .unwrap();
        enqueue_durable_outbox(
            &tx,
            dlq_op,
            "f3_dlq_topic",
            &serde_json::json!({"bad": true}),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }

    let r1 = relay_outbox_batch(&store, 64, |ev| {
        if ev.topic == "f3_dlq_topic" {
            Err("downstream failed".into())
        } else {
            Ok(())
        }
    })
    .await
    .unwrap();
    assert!(r1.processed >= 1);
    assert_eq!(r1.retried, 1);

    // Force due timestamp for remaining retries until DeadLetter (attempts reaches 5).
    for _ in 0..4 {
        let conn = store.acquire().await.unwrap();
        conn.client()
            .execute(
                "UPDATE tbg_origins.outbox_events
                 SET next_attempt_at = clock_timestamp() - interval '1 second'
                 WHERE topic = 'f3_dlq_topic' AND status = 'Pending'",
                &[],
            )
            .await
            .unwrap();
        drop(conn);
        let _ = relay_outbox_batch(&store, 64, |ev| {
            if ev.topic == "f3_dlq_topic" {
                Err("still failing".into())
            } else {
                Ok(())
            }
        })
        .await
        .unwrap();
    }
    {
        let conn = store.acquire().await.unwrap();
        let dlq_status: String = conn
            .client()
            .query_one(
                "SELECT status FROM tbg_origins.outbox_events WHERE operation_id = $1::text::uuid",
                &[&dlq_op.to_hyphenated()],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(dlq_status, "DeadLetter");
    }
    let _ = prune_processed_outbox(&store, 0).await.unwrap();

    // 2. Expired mail sweeper refunds 200 escrowed tokens back to sender (500 -> 300 -> 500).
    let mail_id = {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let mid = send_mail_tx(
            &tx,
            1,
            sender,
            recipient,
            "Gift",
            "Tokens",
            200,
            1, // 1 ms TTL -> immediately expired
            Uuid128::random_v4().unwrap(),
            40_100,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        mid
    };
    tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    let refunded = sweep_expired_mail(&store, 1, 64).await.unwrap();
    assert!(refunded >= 1);
    {
        let conn = store.acquire().await.unwrap();
        let sender_bal: i64 = conn
            .client()
            .query_one(
                "SELECT available FROM tbg_origins.wallet_accounts WHERE world_id = 1 AND character_id = $1",
                &[&(sender as i64)],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            sender_bal, 500,
            "expired mail must refund escrowed tokens to sender"
        );
        let is_refunded: bool = conn
            .client()
            .query_one(
                "SELECT refunded_at IS NOT NULL FROM tbg_origins.mail_messages WHERE mail_id = $1::text::uuid",
                &[&mail_id.to_hyphenated()],
            )
            .await
            .unwrap()
            .get(0);
        assert!(is_refunded);
    }

    // 3. Expired market listing sweeper transitions Active -> Expired while preserving escrow.
    let listing_id = {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let (item_inst, _) = mint_instance_to_inventory_tx(
            &tx,
            1,
            sender,
            "besta_tupi",
            120,
            false,
            Uuid128::random_v4().unwrap(),
            "sweep_mint",
        )
        .await
        .unwrap();
        let lid = market_list_instance_tx(
            &tx,
            1,
            sender,
            item_inst,
            75,
            1, // 1 ms TTL
            Uuid128::random_v4().unwrap(),
            40_200,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        lid
    };
    tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    let expired_listings = sweep_expired_market_listings(&store, 1, 64).await.unwrap();
    assert!(expired_listings >= 1);
    {
        let conn = store.acquire().await.unwrap();
        let status: String = conn
            .client()
            .query_one(
                "SELECT status FROM tbg_origins.market_listings WHERE listing_id = $1::text::uuid",
                &[&listing_id.to_hyphenated()],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(status, "Expired");
    }

    // 4. Trade and session sweepers execute cleanly and full SQL reconciliation holds.
    let _ = sweep_expired_trades(&store, 1, 64).await.unwrap();
    let _ = sweep_expired_sessions(&store, 3600, 64).await.unwrap();
    let conn = store.acquire().await.unwrap();
    reconcile_sql(conn.client(), 1).await.unwrap();
}
