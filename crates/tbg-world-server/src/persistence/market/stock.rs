//! A merchant's finite shared stock: one `npc_shop_stock` row per item, locked in item order,
//! never below zero and never above its maximum. ECO07 production is brought up to date on the
//! locked row before the trade's own change, so every writer sees one consistent level.
use super::production::{self, COLUMNS};
use crate::persistence::{StorageError, statement_failure};
use tbg_world_protocol::MarketResult;
use tokio_postgres::Transaction;

/// Move the merchant's stock by the opposite of the player's side of a deal.
pub(super) async fn shift(
    tx: &Transaction<'_>,
    merchant: &str,
    player_side: &[(&str, i32)],
) -> Result<Result<(), MarketResult>, StorageError> {
    let mut changes: Vec<(&str, i32)> = player_side.to_vec();
    changes.sort_by(|a, b| a.0.cmp(b.0));
    for (item, player_delta) in changes {
        let stock = production::lock(tx, merchant, item).await?;
        let advanced = stock.projected();
        let next = advanced
            .level
            .remaining
            .checked_sub(player_delta)
            .ok_or(StorageError::RejectedOperation)?;
        if next < 0 {
            return Ok(Err(MarketResult::InsufficientStock));
        }
        if next > stock.maximum {
            return Ok(Err(MarketResult::MerchantStockFull));
        }
        production::store(tx, merchant, item, &stock, advanced, next).await?;
    }
    Ok(Ok(()))
}

/// One stock row as a customer sees it now: production applied, nothing written.
pub(super) struct Shelf {
    pub item: String,
    pub remaining: i32,
    pub maximum: i32,
    /// Units per hour: positive produced, negative consumed, 0 a plain stock.
    pub per_hour: i32,
    pub capacity: i32,
}

/// Every stock row of a merchant, projected to the database's current time.
pub(super) async fn levels(
    tx: &Transaction<'_>,
    merchant: &str,
) -> Result<Vec<Shelf>, StorageError> {
    let rows = tx
        .query(
            &format!(
                "SELECT item_id, {COLUMNS} FROM tbg_origins.npc_shop_stock
                 WHERE world_id = 1 AND shop_id = $1 AND maximum_stock IS NOT NULL"
            ),
            &[&merchant],
        )
        .await
        .map_err(statement_failure)?;
    rows.iter()
        .map(|row| {
            let stock = production::Stock::from_row(row, 1)?;
            let active = stock.rate.active();
            Ok(Shelf {
                item: row.get(0),
                remaining: stock.projected().level.remaining,
                maximum: stock.maximum,
                per_hour: if active { stock.rate.per_hour } else { 0 },
                capacity: stock.rate.capacity,
            })
        })
        .collect()
}
