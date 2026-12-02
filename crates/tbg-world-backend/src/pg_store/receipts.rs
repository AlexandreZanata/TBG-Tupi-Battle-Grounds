//! Durable `operation_receipts`, `operation_watermarks` (`BE012-I04`), and `outbox_events` insertion (`BE25` F3).

use serde::Serialize;
use tokio_postgres::Transaction;

use crate::error::{BackendError, BackendResult};
use crate::ids::{OperationId, TimestampMs, Uuid128};
use crate::transactions::IDEMPOTENCY_RETENTION_MS;

use super::map_pg_err;

/// Outcome of checking durable idempotency in PostgreSQL before mutating domain tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DurableReceiptCheck {
    Fresh,
    Replay(String),
}

/// Verifies UUIDv7 24 h retention, `operation_receipts`, and `operation_watermarks` (`BE012-I04`).
///
/// Must execute inside the same SQL transaction as the domain mutation before acknowledging.
pub async fn check_durable_receipt(
    tx: &Transaction<'_>,
    actor_id: &str,
    operation_id: OperationId,
    payload_sha256: [u8; 32],
    now_ms: TimestampMs,
) -> BackendResult<DurableReceiptCheck> {
    if let Some(ts) = operation_id.v7_timestamp_ms()
        && now_ms.saturating_sub(ts) >= IDEMPOTENCY_RETENTION_MS
    {
        return Err(BackendError::Expired(
            "operation_id older than 24 h idempotency retention window".into(),
        ));
    }

    let op_str = operation_id.to_hyphenated();
    let existing = tx
        .query_opt(
            "SELECT actor_id, payload_sha256, response_json::text,
                    (created_at < clock_timestamp() - interval '24 hours') AS expired
             FROM tbg_origins.operation_receipts
             WHERE operation_id = $1::text::uuid",
            &[&op_str],
        )
        .await
        .map_err(|e| map_pg_err("check operation_receipts", e))?;

    if let Some(row) = existing {
        let stored_actor: String = row.get(0);
        let stored_hash: Vec<u8> = row.get(1);
        let response_json: String = row.get(2);
        let expired: bool = row.get(3);
        if stored_actor != actor_id || stored_hash.as_slice() != payload_sha256 {
            return Err(BackendError::IdempotencyConflict(format!(
                "operation_id {op_str} reused with different actor or payload"
            )));
        }
        if expired {
            return Err(BackendError::Expired(format!(
                "operation_id {op_str} exceeded 24 h retention window"
            )));
        }
        return Ok(DurableReceiptCheck::Replay(response_json));
    }

    // Not in receipts: reject if at or below this actor's compacted high-watermark (BE012-I04).
    let watermark = tx
        .query_opt(
            "SELECT watermark_op_id::text FROM tbg_origins.operation_watermarks
             WHERE actor_id = $1",
            &[&actor_id],
        )
        .await
        .map_err(|e| map_pg_err("check operation_watermarks", e))?;
    if let Some(row) = watermark {
        let wm_text: String = row.get(0);
        let wm_id = Uuid128::parse_hyphenated(&wm_text)?;
        if operation_id <= wm_id {
            return Err(BackendError::Expired(format!(
                "operation_id {op_str} at or below actor watermark {wm_text}"
            )));
        }
    }

    Ok(DurableReceiptCheck::Fresh)
}

/// Inserts a committed durable receipt inside the active transaction (`ON CONFLICT` guarded).
pub async fn record_durable_receipt<T: Serialize>(
    tx: &Transaction<'_>,
    operation_id: OperationId,
    actor_id: &str,
    operation_kind: &str,
    payload_sha256: [u8; 32],
    response: &T,
) -> BackendResult<String> {
    let op_str = operation_id.to_hyphenated();
    let response_json = serde_json::to_string(response)
        .map_err(|e| BackendError::InvalidState(format!("encode receipt json: {e}")))?;
    let inserted = tx
        .execute(
            "INSERT INTO tbg_origins.operation_receipts
                 (operation_id, actor_id, operation_kind, payload_sha256, status, response_json)
             VALUES ($1::text::uuid, $2, $3, $4, 'Committed', $5::text::jsonb)
             ON CONFLICT (operation_id) DO NOTHING",
            &[
                &op_str,
                &actor_id,
                &operation_kind,
                &payload_sha256.as_slice(),
                &response_json,
            ],
        )
        .await
        .map_err(|e| map_pg_err("insert operation_receipts", e))?;
    if inserted != 1 {
        return Err(BackendError::IdempotencyConflict(format!(
            "concurrent duplicate operation_id {op_str}"
        )));
    }
    Ok(response_json)
}

/// Inserts an outbox event atomically within the committing domain transaction.
pub async fn enqueue_durable_outbox<T: Serialize>(
    tx: &Transaction<'_>,
    operation_id: OperationId,
    topic: &str,
    payload: &T,
) -> BackendResult<i64> {
    let op_str = operation_id.to_hyphenated();
    let payload_json = serde_json::to_string(payload)
        .map_err(|e| BackendError::InvalidState(format!("encode outbox json: {e}")))?;
    let row = tx
        .query_one(
            "INSERT INTO tbg_origins.outbox_events (operation_id, topic, payload_json)
             VALUES ($1::text::uuid, $2, $3::text::jsonb)
             RETURNING event_id",
            &[&op_str, &topic, &payload_json],
        )
        .await
        .map_err(|e| map_pg_err("insert outbox_events", e))?;
    Ok(row.get(0))
}

/// Advances `operation_watermarks` for actors with receipts older than `retention_seconds`
/// and compacts those expired receipts. Must run on the migrator/maintenance role because
/// `tbg_origins_runtime` keeps append-only grants on `operation_receipts`.
pub async fn compact_expired_receipts(
    tx: &Transaction<'_>,
    retention_seconds: i64,
) -> BackendResult<u64> {
    let expired_rows = tx
        .query(
            "SELECT actor_id, operation_id::text
             FROM tbg_origins.operation_receipts
             WHERE created_at <= clock_timestamp() - ($1::bigint * interval '1 second')
             ORDER BY actor_id, operation_id",
            &[&retention_seconds],
        )
        .await
        .map_err(|e| map_pg_err("select expired receipts", e))?;
    if expired_rows.is_empty() {
        return Ok(0);
    }

    let mut per_actor_max: std::collections::BTreeMap<String, Uuid128> =
        std::collections::BTreeMap::new();
    for row in &expired_rows {
        let actor: String = row.get(0);
        let op_text: String = row.get(1);
        let op_id = Uuid128::parse_hyphenated(&op_text)?;
        per_actor_max
            .entry(actor)
            .and_modify(|cur| {
                if op_id > *cur {
                    *cur = op_id;
                }
            })
            .or_insert(op_id);
    }

    for (actor, max_op) in per_actor_max {
        let max_str = max_op.to_hyphenated();
        tx.execute(
            "INSERT INTO tbg_origins.operation_watermarks (actor_id, watermark_op_id, updated_at)
             VALUES ($1, $2::text::uuid, clock_timestamp())
             ON CONFLICT (actor_id) DO UPDATE
               SET watermark_op_id = GREATEST(
                       tbg_origins.operation_watermarks.watermark_op_id::text,
                       EXCLUDED.watermark_op_id::text
                   )::uuid,
                   updated_at = clock_timestamp()",
            &[&actor, &max_str],
        )
        .await
        .map_err(|e| map_pg_err("advance operation_watermarks", e))?;
    }

    let deleted = tx
        .execute(
            "DELETE FROM tbg_origins.operation_receipts
             WHERE created_at <= clock_timestamp() - ($1::bigint * interval '1 second')",
            &[&retention_seconds],
        )
        .await
        .map_err(|e| map_pg_err("delete expired operation_receipts", e))?;
    Ok(deleted)
}
