//! Private ranch receipts: the next operation revision, the receipt a purchase wrote, and the
//! replay of a committed request. Nothing here is loaded at login.
use super::super::{StorageError, statement_failure};
use tbg_world_protocol::{RanchPayment, RanchReceipt, RanchResult};
use tokio_postgres::{Row, Transaction};

pub(super) async fn next_revision(tx: &Transaction<'_>, who: i64) -> Result<i64, StorageError> {
    Ok(tx
        .query_one(
            "SELECT COALESCE(max(revision), 0) + 1 FROM tbg_origins.ranch_receipts
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

fn payment(key: &str) -> RanchPayment {
    match key {
        "materials" => RanchPayment::Materials,
        "mixed" => RanchPayment::Mixed,
        _ => RanchPayment::Coins,
    }
}

fn view(row: &Row) -> RanchReceipt {
    let clamp = |value: i64| u32::try_from(value.max(0)).unwrap_or(u32::MAX);
    RanchReceipt {
        revision: u64::try_from(row.get::<_, i64>(0)).unwrap_or(0),
        instance: u64::try_from(row.get::<_, i64>(1)).unwrap_or(0),
        coat: row.get(2),
        payment: payment(row.get(3)),
        price: clamp(row.get(4)),
        coins: clamp(row.get(5)),
        units: u16::try_from(row.get::<_, i32>(6)).unwrap_or(u16::MAX),
        unix_seconds: u64::try_from(row.get::<_, i64>(7)).unwrap_or(0),
    }
}

const COLUMNS: &str = "r.revision, r.instance_id, m.mount_content_id, r.payment, r.price,
    r.coins, r.units, extract(epoch FROM r.created_at)::bigint";

pub(super) async fn find(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
) -> Result<Option<RanchReceipt>, StorageError> {
    Ok(tx
        .query_opt(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.ranch_receipts r
                 JOIN tbg_origins.mount_instances m USING (instance_id)
                 WHERE r.world_id = 1 AND r.character_id = $1 AND r.revision = $2"
            ),
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
        .as_ref()
        .map(view))
}

/// A revision below the next one was committed: the same individual replays its receipt,
/// any other request under that revision is a conflict and changes nothing.
pub(super) async fn replay(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    instance: u64,
) -> Result<(RanchResult, Option<RanchReceipt>), StorageError> {
    let Some(receipt) = find(tx, who, revision).await? else {
        return Ok((RanchResult::Conflict, None));
    };
    if receipt.instance == instance {
        Ok((RanchResult::Applied, Some(receipt)))
    } else {
        Ok((RanchResult::Conflict, None))
    }
}
