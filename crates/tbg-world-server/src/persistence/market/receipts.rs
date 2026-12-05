//! Private commerce receipts: the next operation revision, replay of a committed request,
//! and the character's paginated history. Nothing here is loaded at login.
use super::{Request, deal};
use crate::persistence::{StorageError, statement_failure};
use tbg_world_protocol::{MAX_MARKET_HISTORY, MarketReceipt, MarketResult};
use tokio_postgres::{Row, Transaction};

pub(super) async fn next_revision(tx: &Transaction<'_>, who: i64) -> Result<i64, StorageError> {
    Ok(tx
        .query_one(
            "SELECT COALESCE(max(revision), 0) + 1 FROM tbg_origins.merchant_receipts
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

pub(super) async fn insert(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    merchant: &str,
    deal: &deal::Deal<'_>,
    tx_id: Option<&str>,
    order_cycle: Option<i64>,
) -> Result<(), StorageError> {
    let items: Vec<&str> = deal.goods.iter().map(|(id, _)| *id).collect();
    let deltas: Vec<i32> = deal.goods.iter().map(|(_, d)| *d).collect();
    tx.execute(
        "INSERT INTO tbg_origins.merchant_receipts (world_id, character_id, revision, merchant_id,
             kind, offer_id, offer_index, quantity, unit_price, price_revision, item_id, items,
             item_deltas, coins, tx_id, order_cycle)
         VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14::text::uuid, $15)",
        &[
            &who,
            &revision,
            &merchant,
            &deal.kind,
            &deal.offer_id,
            &i16::from(deal.offer_index),
            &deal.quantity,
            &deal.unit_price,
            &deal.price_revision,
            &deal.item,
            &items,
            &deltas,
            &deal.coins,
            &tx_id,
            &order_cycle,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

const COLUMNS: &str = "revision, kind, merchant_id, item_id, items, item_deltas, coins,
    extract(epoch FROM created_at)::bigint";

fn view(row: &Row) -> MarketReceipt {
    let item: String = row.get(3);
    let items: Vec<String> = row.get(4);
    let deltas: Vec<i32> = row.get(5);
    let quantity = items
        .iter()
        .zip(&deltas)
        .find(|(id, _)| **id == item)
        .map_or(0, |(_, d)| d.unsigned_abs());
    MarketReceipt {
        revision: row.get::<_, i64>(0) as u64,
        kind: match row.get::<_, &str>(1) {
            "buy" => 1,
            "sell" => 2,
            "order" => 4,
            _ => 3,
        },
        merchant: row.get(2),
        item_id: item,
        quantity: u16::try_from(quantity).unwrap_or(u16::MAX),
        coins: row.get(6),
        unix_seconds: row.get::<_, i64>(7).max(0) as u64,
    }
}

pub(super) async fn find(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
) -> Result<Option<MarketReceipt>, StorageError> {
    Ok(tx
        .query_opt(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.merchant_receipts
                 WHERE world_id = 1 AND character_id = $1 AND revision = $2"
            ),
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
        .as_ref()
        .map(view))
}

/// The committed request at this revision: the same terms replay it, any other conflicts.
pub(super) async fn replay(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    req: &Request,
) -> Result<(MarketResult, Option<MarketReceipt>), StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT merchant_id, kind, offer_index, quantity, unit_price, price_revision
             FROM tbg_origins.merchant_receipts
             WHERE world_id = 1 AND character_id = $1 AND revision = $2",
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok((MarketResult::Stale, None));
    };
    let terms = match req.action {
        tbg_world_protocol::MarketAction::Buy {
            offer,
            quantity,
            unit_price,
        } => Some(("buy", offer, i32::from(quantity), i64::from(unit_price))),
        tbg_world_protocol::MarketAction::Sell {
            offer,
            quantity,
            unit_price,
        } => Some(("sell", offer, i32::from(quantity), i64::from(unit_price))),
        tbg_world_protocol::MarketAction::Barter { offer, times } => {
            Some(("barter", offer, i32::from(times), 0))
        }
        // ECO07: the reward per lot is the catalog's; a removed order can only conflict.
        tbg_world_protocol::MarketAction::Deliver { order, lots } => req
            .shop()
            .ok()
            .and_then(|(_, m)| m.orders.get(usize::from(order)))
            .map(|o| ("order", order, i32::from(lots), o.reward_coins)),
        _ => None,
    };
    let same = terms.is_some_and(|(kind, offer, quantity, price)| {
        row.get::<_, &str>(0) == req.merchant
            && row.get::<_, &str>(1) == kind
            && row.get::<_, i16>(2) == i16::from(offer)
            && row.get::<_, i32>(3) == quantity
            && row.get::<_, i64>(4) == price
            && i64::from(row.get::<_, i32>(5)) == i64::from(req.prices)
    });
    if !same {
        return Ok((MarketResult::Conflict, None));
    }
    Ok((MarketResult::Applied, find(tx, who, revision).await?))
}

/// One page of the character's receipts, newest first, and whether an older page exists.
pub(super) async fn page(
    tx: &Transaction<'_>,
    who: i64,
    index: u16,
) -> Result<(u16, bool, Vec<MarketReceipt>), StorageError> {
    let size = MAX_MARKET_HISTORY as i64;
    let rows = tx
        .query(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.merchant_receipts
                 WHERE world_id = 1 AND character_id = $1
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
        rows.iter().take(MAX_MARKET_HISTORY).map(view).collect(),
    ))
}
