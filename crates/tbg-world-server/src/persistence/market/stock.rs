//! A merchant's finite shared stock: one `npc_shop_stock` row per item, locked in item order,
//! never below zero and never above its maximum.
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
        let row = tx
            .query_opt(
                "SELECT remaining_stock, maximum_stock FROM tbg_origins.npc_shop_stock
                 WHERE world_id = 1 AND shop_id = $1 AND item_id = $2 FOR UPDATE",
                &[&merchant, &item],
            )
            .await
            .map_err(statement_failure)?
            .ok_or(StorageError::Incompatible)?;
        let remaining: Option<i32> = row.get(0);
        let maximum: Option<i32> = row.get(1);
        let (Some(remaining), Some(maximum)) = (remaining, maximum) else {
            return Err(StorageError::Incompatible);
        };
        let next = remaining
            .checked_sub(player_delta)
            .ok_or(StorageError::RejectedOperation)?;
        if next < 0 {
            return Ok(Err(MarketResult::InsufficientStock));
        }
        if next > maximum {
            return Ok(Err(MarketResult::MerchantStockFull));
        }
        tx.execute(
            "UPDATE tbg_origins.npc_shop_stock
             SET remaining_stock = $3, updated_at = clock_timestamp()
             WHERE world_id = 1 AND shop_id = $1 AND item_id = $2",
            &[&merchant, &item, &next],
        )
        .await
        .map_err(statement_failure)?;
    }
    Ok(Ok(()))
}

/// `(item, remaining, maximum)` of every stock row of a merchant.
pub(super) async fn levels(
    tx: &Transaction<'_>,
    merchant: &str,
) -> Result<Vec<(String, i32, i32)>, StorageError> {
    Ok(tx
        .query(
            "SELECT item_id, remaining_stock, maximum_stock FROM tbg_origins.npc_shop_stock
             WHERE world_id = 1 AND shop_id = $1 AND maximum_stock IS NOT NULL",
            &[&merchant],
        )
        .await
        .map_err(statement_failure)?
        .iter()
        .map(|r| (r.get(0), r.get::<_, Option<i32>>(1).unwrap_or(0), r.get(2)))
        .collect())
}
