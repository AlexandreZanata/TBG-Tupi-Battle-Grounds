//! Private crafting receipts: the next operation revision, replay of a committed craft, a
//! receipt by revision and the paginated history. Nothing here is loaded at login.
use super::Request;
use crate::persistence::{StorageError, statement_failure};
use tbg_world_protocol::{CraftAction, CraftGood, CraftReceipt, CraftResult, MAX_WORKSHOP_HISTORY};
use tokio_postgres::{Row, Transaction};

pub(super) async fn next_revision(tx: &Transaction<'_>, who: i64) -> Result<i64, StorageError> {
    Ok(tx
        .query_one(
            "SELECT COALESCE(max(revision), 0) + 1 FROM tbg_origins.crafting_receipts
             WHERE world_id = 1 AND character_id = $1 AND revision IS NOT NULL",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

const COLUMNS: &str = "revision, station_id, batch, items, item_deltas, fee_paid,
    extract(epoch FROM created_at)::bigint";

fn quantity(value: i32) -> u16 {
    u16::try_from(value.unsigned_abs()).unwrap_or(u16::MAX)
}

fn view(row: &Row) -> CraftReceipt {
    let items: Vec<String> = row.get(3);
    let deltas: Vec<i32> = row.get(4);
    let mut goods: Vec<(String, i32)> = items.into_iter().zip(deltas).collect();
    let output = goods
        .iter()
        .position(|(_, d)| *d > 0)
        .map(|i| goods.remove(i))
        .unwrap_or_default();
    CraftReceipt {
        revision: row.get::<_, i64>(0) as u64,
        station: row.get(1),
        batch: u16::try_from(row.get::<_, i32>(2)).unwrap_or(u16::MAX),
        output: CraftGood {
            item_id: output.0,
            quantity: quantity(output.1),
        },
        consumed: goods
            .into_iter()
            .map(|(item_id, d)| CraftGood {
                item_id,
                quantity: quantity(d),
            })
            .collect(),
        coins: row.get::<_, i64>(5).max(0) as u64,
        unix_seconds: row.get::<_, i64>(6).max(0) as u64,
    }
}

pub(super) async fn find(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
) -> Result<Option<CraftReceipt>, StorageError> {
    Ok(tx
        .query_opt(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.crafting_receipts
                 WHERE world_id = 1 AND character_id = $1 AND revision = $2"
            ),
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
        .as_ref()
        .map(view))
}

/// The committed craft at this revision: the same terms replay it, any other conflicts.
pub(super) async fn replay(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    req: &Request,
) -> Result<(CraftResult, Option<CraftReceipt>), StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT station_id, recipe_index, batch, catalog_revision
             FROM tbg_origins.crafting_receipts
             WHERE world_id = 1 AND character_id = $1 AND revision = $2",
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok((CraftResult::Stale, None));
    };
    let CraftAction::Craft { recipe, batch } = req.action else {
        return Ok((CraftResult::Conflict, None));
    };
    let same = req.station.as_deref() == Some(row.get::<_, &str>(0))
        && row.get::<_, i16>(1) == i16::from(recipe)
        && row.get::<_, i32>(2) == i32::from(batch)
        && i64::from(row.get::<_, i32>(3)) == i64::from(req.catalog);
    if !same {
        return Ok((CraftResult::Conflict, None));
    }
    Ok((CraftResult::Applied, find(tx, who, revision).await?))
}

/// One page of the character's crafting receipts, newest first, and whether more exist.
pub(super) async fn page(
    tx: &Transaction<'_>,
    who: i64,
    index: u16,
) -> Result<(u16, bool, Vec<CraftReceipt>), StorageError> {
    let size = MAX_WORKSHOP_HISTORY as i64;
    let rows = tx
        .query(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.crafting_receipts
                 WHERE world_id = 1 AND character_id = $1 AND revision IS NOT NULL
                 ORDER BY revision DESC LIMIT $2 OFFSET $3"
            ),
            &[&who, &(size + 1), &(i64::from(index) * size)],
        )
        .await
        .map_err(statement_failure)?;
    let more = rows.len() as i64 > size;
    Ok((
        index,
        more,
        rows.iter().take(MAX_WORKSHOP_HISTORY).map(view).collect(),
    ))
}
