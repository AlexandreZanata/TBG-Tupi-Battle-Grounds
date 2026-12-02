//! Real PostgreSQL transactional outbox relay (`FOR UPDATE SKIP LOCKED`) and bounded expiry sweepers (`BE010`, `BE012`, `BE25` F3).

use crate::error::{BackendError, BackendResult};
use crate::ids::{OperationId, Uuid128, WorldId};

/// Maximum delivery attempts before an outbox event transitions to `DeadLetter` (`BE24` §3.4).
pub const MAX_OUTBOX_ATTEMPTS: i32 = 5;

use super::commerce::deliver_instance_to_character_or_pending;
use super::wallet::{
    PgWalletEntry, lock_wallets_canonical, post_balanced_entries, update_wallet_balances,
};
use super::{PgBackendStore, begin_guarded_tx, i64_id, map_pg_err, u64_id};

/// One pending outbox row claimed via `FOR UPDATE SKIP LOCKED`.
#[derive(Debug, Clone)]
pub struct PgOutboxEvent {
    pub event_id: i64,
    pub operation_id: OperationId,
    pub topic: String,
    pub payload_json: String,
    pub attempts: i32,
}

/// Summary of one `relay_outbox_batch` execution.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OutboxRelayReport {
    pub processed: u64,
    pub retried: u64,
    pub dead_lettered: u64,
}

/// Claims up to `batch_limit` due `Pending` rows in `tbg_origins.outbox_events` using
/// `FOR UPDATE SKIP LOCKED`, dispatches each to `deliver`, marks `Processed` on success,
/// or schedules exponential backoff until `MAX_OUTBOX_ATTEMPTS` -> `DeadLetter` (`BE24` §3.4).
pub async fn relay_outbox_batch<F>(
    store: &PgBackendStore,
    batch_limit: i64,
    mut deliver: F,
) -> BackendResult<OutboxRelayReport>
where
    F: FnMut(&PgOutboxEvent) -> Result<(), String>,
{
    let limit = batch_limit.clamp(1, 256);
    let mut conn = store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;

    let rows = tx
        .query(
            "SELECT event_id, operation_id::text, topic, payload_json::text, attempts
             FROM tbg_origins.outbox_events
             WHERE status = 'Pending' AND next_attempt_at <= clock_timestamp()
             ORDER BY event_id ASC
             LIMIT $1
             FOR UPDATE SKIP LOCKED",
            &[&limit],
        )
        .await
        .map_err(|e| map_pg_err("poll outbox_events", e))?;

    let mut report = OutboxRelayReport::default();
    for row in rows {
        let op_str: String = row.get(1);
        let ev = PgOutboxEvent {
            event_id: row.get(0),
            operation_id: Uuid128::parse_hyphenated(&op_str)?,
            topic: row.get(2),
            payload_json: row.get(3),
            attempts: row.get(4),
        };
        match deliver(&ev) {
            Ok(()) => {
                tx.execute(
                    "UPDATE tbg_origins.outbox_events
                     SET status = 'Processed', processed_at = clock_timestamp()
                     WHERE event_id = $1",
                    &[&ev.event_id],
                )
                .await
                .map_err(|e| map_pg_err("mark outbox Processed", e))?;
                report.processed += 1;
            }
            Err(_err_msg) => {
                let next_attempts = ev.attempts.saturating_add(1);
                if next_attempts >= MAX_OUTBOX_ATTEMPTS {
                    tx.execute(
                        "UPDATE tbg_origins.outbox_events
                         SET status = 'DeadLetter', attempts = $2
                         WHERE event_id = $1",
                        &[&ev.event_id, &next_attempts],
                    )
                    .await
                    .map_err(|e| map_pg_err("mark outbox DeadLetter", e))?;
                    report.dead_lettered += 1;
                } else {
                    let backoff_secs: i64 = 1_i64 << next_attempts.min(10);
                    tx.execute(
                        "UPDATE tbg_origins.outbox_events
                         SET attempts = $2,
                             next_attempt_at = clock_timestamp() + ($3::bigint * interval '1 second')
                         WHERE event_id = $1",
                        &[&ev.event_id, &next_attempts, &backoff_secs],
                    )
                    .await
                    .map_err(|e| map_pg_err("schedule outbox retry", e))?;
                    report.retried += 1;
                }
            }
        }
    }
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit outbox relay", e))?;
    Ok(report)
}

/// Deletes `Processed` outbox rows older than `retention_seconds` (`BE24` §3.4: 7 days default).
pub async fn prune_processed_outbox(
    store: &PgBackendStore,
    retention_seconds: i64,
) -> BackendResult<u64> {
    let mut conn = store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let deleted = tx
        .execute(
            "DELETE FROM tbg_origins.outbox_events
             WHERE status = 'Processed'
               AND processed_at <= clock_timestamp() - ($1::bigint * interval '1 second')",
            &[&retention_seconds],
        )
        .await
        .map_err(|e| map_pg_err("prune processed outbox", e))?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit outbox prune", e))?;
    Ok(deleted)
}

/// Deletes expired or long-revoked session rows past chain retention (`BE24` §3.4).
pub async fn sweep_expired_sessions(
    store: &PgBackendStore,
    retention_seconds: i64,
    batch_limit: i64,
) -> BackendResult<u64> {
    let limit = batch_limit.clamp(1, 512);
    let mut conn = store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let deleted = tx
        .execute(
            "DELETE FROM tbg_origins.account_sessions
             WHERE session_id IN (
                 SELECT session_id FROM tbg_origins.account_sessions
                 WHERE (revoked_at IS NOT NULL
                        AND revoked_at <= clock_timestamp() - ($1::bigint * interval '1 second'))
                    OR (revoked_at IS NULL
                        AND expires_at <= clock_timestamp() - ($1::bigint * interval '1 second'))
                 LIMIT $2
             )",
            &[&retention_seconds, &limit],
        )
        .await
        .map_err(|e| map_pg_err("sweep expired account_sessions", e))?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit session sweep", e))?;
    Ok(deleted)
}

/// Transitions expired `Active` marketplace listings to `Expired` (keeping `market_escrow` safe).
pub async fn sweep_expired_market_listings(
    store: &PgBackendStore,
    world_id: WorldId,
    batch_limit: i64,
) -> BackendResult<u64> {
    let world = i64_id(world_id, "world_id")?;
    let limit = batch_limit.clamp(1, 256);
    let mut conn = store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.market_listings
             SET status = 'Expired', updated_at = clock_timestamp()
             WHERE listing_id IN (
                 SELECT listing_id FROM tbg_origins.market_listings
                 WHERE world_id = $1 AND status = 'Active' AND expires_at <= clock_timestamp()
                 ORDER BY expires_at ASC
                 LIMIT $2
                 FOR UPDATE SKIP LOCKED
             )",
            &[&world, &limit],
        )
        .await
        .map_err(|e| map_pg_err("sweep expired market listings", e))?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit market expiry sweep", e))?;
    Ok(updated)
}

/// Expires stale open trades and releases any reserved tokens and `resource_reservations`.
pub async fn sweep_expired_trades(
    store: &PgBackendStore,
    world_id: WorldId,
    batch_limit: i64,
) -> BackendResult<u64> {
    let world = i64_id(world_id, "world_id")?;
    let limit = batch_limit.clamp(1, 128);
    let mut conn = store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;

    let rows = tx
        .query(
            "SELECT trade_id::text, char_a, char_b
             FROM tbg_origins.trade_sessions
             WHERE world_id = $1
               AND state NOT IN ('Completed', 'Cancelled', 'Expired')
               AND expires_at <= clock_timestamp()
             ORDER BY expires_at ASC
             LIMIT $2
             FOR UPDATE SKIP LOCKED",
            &[&world, &limit],
        )
        .await
        .map_err(|e| map_pg_err("select expired trades", e))?;

    let mut expired_count = 0u64;
    for row in rows {
        let trade_str: String = row.get(0);
        let char_a = u64_id(row.get(1), "char_a")?;
        let char_b = u64_id(row.get(2), "char_b")?;

        let offers = tx
            .query(
                "SELECT character_id, offered_tokens
                 FROM tbg_origins.trade_offers
                 WHERE world_id = $1 AND trade_id = $2::text::uuid",
                &[&world, &trade_str],
            )
            .await
            .map_err(|e| map_pg_err("read expired trade offers", e))?;
        let wallets = lock_wallets_canonical(&tx, world_id, &[char_a, char_b]).await?;
        for offer in offers {
            let cid = u64_id(offer.get(0), "offer char_id")?;
            let tokens: i64 = offer.get(1);
            if tokens > 0
                && let Some(w) = wallets.get(&cid)
            {
                let release = tokens.min(w.reserved);
                update_wallet_balances(
                    &tx,
                    world_id,
                    cid,
                    w.available + release,
                    w.reserved - release,
                )
                .await?;
            }
        }
        tx.execute(
            "UPDATE tbg_origins.trade_sessions
             SET state = 'Expired', updated_at = clock_timestamp()
             WHERE world_id = $1 AND trade_id = $2::text::uuid",
            &[&world, &trade_str],
        )
        .await
        .map_err(|e| map_pg_err("mark trade Expired", e))?;
        expired_count += 1;
    }

    tx.execute(
        "UPDATE tbg_origins.resource_reservations
         SET state = 'Expired'
         WHERE world_id = $1 AND state = 'Active' AND expires_at <= clock_timestamp()",
        &[&world],
    )
    .await
    .map_err(|e| map_pg_err("expire stale resource_reservations", e))?;

    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit trade expiry sweep", e))?;
    Ok(expired_count)
}

/// Refunds unsettled expired mail attachments back to sender (`EscrowPool` -> sender wallet
/// + optional item instance back to inventory or `pending_rewards`) atomically (`BE010`, `BE24` §3.4).
pub async fn sweep_expired_mail(
    store: &PgBackendStore,
    world_id: WorldId,
    batch_limit: i64,
) -> BackendResult<u64> {
    let world = i64_id(world_id, "world_id")?;
    let limit = batch_limit.clamp(1, 128);
    let mut conn = store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;

    let rows = tx
        .query(
            "SELECT mail_id::text, sender_id, attached_tokens, attached_item_id, attached_instance_id::text
             FROM tbg_origins.mail_messages
             WHERE world_id = $1
               AND claimed_at IS NULL
               AND refunded_at IS NULL
               AND expires_at <= clock_timestamp()
             ORDER BY expires_at ASC
             LIMIT $2
             FOR UPDATE SKIP LOCKED",
            &[&world, &limit],
        )
        .await
        .map_err(|e| map_pg_err("select expired mail", e))?;

    let mut refunded = 0u64;
    for row in rows {
        let mail_str: String = row.get(0);
        let sender_i64: i64 = row.get(1);
        let sender_id = u64_id(sender_i64, "sender_id")?;
        let attached_tokens: i64 = row.get(2);
        let attached_item: Option<String> = row.get(3);
        let attached_inst: Option<String> = row.get(4);

        let refund_op = Uuid128::random_v4()?;
        if attached_tokens > 0 {
            let wallets = lock_wallets_canonical(&tx, world_id, &[sender_id]).await?;
            let ws = wallets[&sender_id];
            post_balanced_entries(
                &tx,
                refund_op,
                "mail_refund_tokens",
                &[
                    PgWalletEntry {
                        account_kind: "EscrowPool",
                        account_ref: "mail_escrow".to_string(),
                        delta_amount: -attached_tokens,
                    },
                    PgWalletEntry {
                        account_kind: "Character",
                        account_ref: format!("char:{sender_id}"),
                        delta_amount: attached_tokens,
                    },
                ],
            )
            .await?;
            update_wallet_balances(
                &tx,
                world_id,
                sender_id,
                ws.available + attached_tokens,
                ws.reserved,
            )
            .await?;
        }
        if let (Some(item_id), Some(inst_str)) = (attached_item, attached_inst) {
            deliver_instance_to_character_or_pending(
                &tx, world, sender_i64, &item_id, &inst_str, refund_op,
            )
            .await?;
        }
        let updated = tx
            .execute(
                "UPDATE tbg_origins.mail_messages
                 SET refunded_at = clock_timestamp()
                 WHERE mail_id = $1::text::uuid AND claimed_at IS NULL AND refunded_at IS NULL",
                &[&mail_str],
            )
            .await
            .map_err(|e| map_pg_err("mark mail refunded", e))?;
        if updated != 1 {
            return Err(BackendError::InvalidState(
                "expired mail state changed concurrently".into(),
            ));
        }
        refunded += 1;
    }

    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit expired mail sweep", e))?;
    Ok(refunded)
}
