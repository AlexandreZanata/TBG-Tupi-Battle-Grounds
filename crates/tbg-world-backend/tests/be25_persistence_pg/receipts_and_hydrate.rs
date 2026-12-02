//! Durable idempotency, 24 h watermark compaction across restart, refresh-token reuse revocation, and fail-closed DB outage (`BE012`, `BE014`, `BE25` F3).

use std::time::Duration;

use tbg_world_backend::accounts::AuthConfig;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{Uuid128, sha256_bytes};
use tbg_world_backend::pg_store::accounts::{
    authenticate_session, create_session_with_takeover, rotate_refresh_session,
};
use tbg_world_backend::pg_store::hydrate::hydrate_engine_from_pg;
use tbg_world_backend::pg_store::receipts::compact_expired_receipts;
use tbg_world_backend::pg_store::wallet::credit_from_mint_tx;
use tbg_world_backend::pg_store::{begin_guarded_tx, open_client};

use crate::support::{create_funded_character, fixture, runtime_store};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn durable_idempotency_watermark_hydration_and_refresh_reuse_revocation() {
    let (mig_url, _, catalog) = fixture().await;
    let store = runtime_store().await;
    let (acc, ch) = create_funded_character(&store, "f3_idem_user", "IdemHero", 100, 30_000).await;

    // 1. Exact replay returns cached balance; different payload conflicts.
    let op_id = Uuid128::v7_at(30_100).unwrap();
    let actor = format!("char:{ch}");
    {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let b1 = credit_from_mint_tx(&tx, 1, ch, 50, "quest_reward", &actor, op_id, 30_100)
            .await
            .unwrap();
        assert_eq!(b1, 150);
        tx.commit().await.unwrap();
    }
    {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let b2 = credit_from_mint_tx(&tx, 1, ch, 50, "quest_reward", &actor, op_id, 30_200)
            .await
            .unwrap();
        assert_eq!(b2, 150, "idempotent replay must not credit twice");
        let conflict =
            credit_from_mint_tx(&tx, 1, ch, 99, "quest_reward", &actor, op_id, 30_200).await;
        assert!(matches!(
            conflict,
            Err(BackendError::IdempotencyConflict(_))
        ));
        tx.commit().await.unwrap();
    }

    // 2. Compact receipt (backdating created_at > 24 h on migrator) -> advances watermark
    //    and refuses the old operation_id instead of re-executing, both in SQL and after restart hydration!
    {
        let mut mig = open_client(mig_url, Duration::from_secs(5)).await.unwrap();
        let tx = begin_guarded_tx(&mut mig).await.unwrap();
        tx.execute(
            "UPDATE tbg_origins.operation_receipts
             SET created_at = clock_timestamp() - interval '25 hours'
             WHERE operation_id = $1::text::uuid",
            &[&op_id.to_hyphenated()],
        )
        .await
        .unwrap();
        let compacted = compact_expired_receipts(&tx, 24 * 3600).await.unwrap();
        assert!(compacted >= 1);
        tx.commit().await.unwrap();
    }
    {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let expired =
            credit_from_mint_tx(&tx, 1, ch, 50, "quest_reward", &actor, op_id, 30_300).await;
        assert!(
            matches!(expired, Err(BackendError::Expired(_))),
            "compacted operation_id must be refused via operation_watermarks: {expired:?}"
        );
    }

    // 3. Hydrate a brand-new BackendEngine from PostgreSQL (simulated worker restart)
    //    and verify balance + watermark survived intact.
    {
        let conn = store.acquire().await.unwrap();
        let hydrated = hydrate_engine_from_pg(
            conn.client(),
            1,
            catalog.clone(),
            AuthConfig::fast_test(),
            30_400,
        )
        .await
        .unwrap();
        assert_eq!(hydrated.ledger.balance(ch).available, 150);
        assert_eq!(hydrated.receipts.actor_watermark(&actor), Some(op_id));
    }

    // 4. Refresh token rotation and rotated-token reuse chain revocation (`BE014`).
    let tok1 = sha256_bytes(b"f3-access-1");
    let ref1 = sha256_bytes(b"f3-refresh-1");
    let tok2 = sha256_bytes(b"f3-access-2");
    let ref2 = sha256_bytes(b"f3-refresh-2");
    let tok3 = sha256_bytes(b"f3-access-3");
    let ref3 = sha256_bytes(b"f3-refresh-3");
    {
        let mut conn = store.acquire().await.unwrap();
        let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let (_, session_gen) = create_session_with_takeover(&tx, acc, tok1, ref1, 600_000)
            .await
            .unwrap();
        let (_, _, session_gen2) =
            rotate_refresh_session(&tx, ref1, tok2, ref2, 600_000, 86_400_000)
                .await
                .unwrap();
        assert_eq!(session_gen, session_gen2);
        tx.commit().await.unwrap();

        // Replaying retired `ref1` must fail AND revoke the live `tok2` session!
        let tx2 = begin_guarded_tx(conn.client_mut()).await.unwrap();
        let replay = rotate_refresh_session(&tx2, ref1, tok3, ref3, 600_000, 86_400_000).await;
        assert!(matches!(replay, Err(BackendError::Unauthorized(_))));
        tx2.commit().await.unwrap();

        let auth_after = authenticate_session(conn.client(), tok2, Some(session_gen)).await;
        assert!(
            matches!(auth_after, Err(BackendError::Unauthorized(_))),
            "live session in compromised refresh chain must be revoked: {auth_after:?}"
        );
    }

    // 5. Fail-closed availability check (`BE012-I05`).
    store.set_available(false);
    assert!(matches!(
        store.acquire().await,
        Err(BackendError::DatabaseUnavailable(_))
    ));
    assert!(store.health_probe().await);
    assert!(store.is_available());
}
