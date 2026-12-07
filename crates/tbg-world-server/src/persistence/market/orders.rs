//! ECO07 supply orders: the cycle a delivery falls in, the shared lot count of that cycle
//! (locked after the merchant's stock rows and before the wallet) and the per-character share
//! counted from receipts under the character's progression lock.
use crate::persistence::{StorageError, statement_failure};
use tbg_world_backend::{content::OrderDef, production};
use tbg_world_protocol::{MarketOrder, MarketResult};
use tokio_postgres::Transaction;

/// The database clock in whole Unix seconds; the only time source for order cycles.
pub(super) async fn now_seconds(tx: &Transaction<'_>) -> Result<i64, StorageError> {
    Ok(tx
        .query_one(
            "SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

async fn delivered_by(
    tx: &Transaction<'_>,
    who: i64,
    merchant: &str,
    order: &str,
    cycle: i64,
) -> Result<i64, StorageError> {
    Ok(tx
        .query_one(
            "SELECT COALESCE(SUM(quantity), 0)::bigint FROM tbg_origins.merchant_receipts
             WHERE world_id = 1 AND character_id = $1 AND merchant_id = $2 AND kind = 'order'
               AND offer_id = $3 AND order_cycle = $4",
            &[&who, &merchant, &order, &cycle],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// Take `lots` from this cycle of the order, or say why not. Returns the cycle on success.
pub(super) async fn claim(
    tx: &Transaction<'_>,
    who: i64,
    merchant: &str,
    order: &OrderDef,
    lots: i32,
) -> Result<Result<i64, MarketResult>, StorageError> {
    let (cycle, _) = production::order_cycle(now_seconds(tx).await?, order.cycle_hours);
    let mine = delivered_by(tx, who, merchant, &order.id, cycle).await?;
    if mine + i64::from(lots) > i64::from(order.lots_per_character) {
        return Ok(Err(MarketResult::OrderLimit));
    }
    tx.execute(
        "INSERT INTO tbg_origins.merchant_order_cycles (world_id, merchant_id, order_id, cycle)
         VALUES (1, $1, $2, $3) ON CONFLICT DO NOTHING",
        &[&merchant, &order.id, &cycle],
    )
    .await
    .map_err(statement_failure)?;
    let delivered: i32 = tx
        .query_one(
            "SELECT delivered_lots FROM tbg_origins.merchant_order_cycles
             WHERE world_id = 1 AND merchant_id = $1 AND order_id = $2 AND cycle = $3
             FOR UPDATE",
            &[&merchant, &order.id, &cycle],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    let total = i64::from(delivered) + i64::from(lots);
    if total > i64::from(order.lots_per_cycle) {
        return Ok(Err(MarketResult::OrderFilled));
    }
    tx.execute(
        "UPDATE tbg_origins.merchant_order_cycles SET delivered_lots = $4
         WHERE world_id = 1 AND merchant_id = $1 AND order_id = $2 AND cycle = $3",
        &[&merchant, &order.id, &cycle, &(total as i32)],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Ok(cycle))
}

fn clamp16(value: i64) -> u16 {
    u16::try_from(value.max(0)).unwrap_or(u16::MAX)
}

/// The recipient's view of every order this cycle (batched: 2 queries total, zero N+1).
/// `owned` is the player's quantity of each order's requested good, in order.
pub(super) async fn view(
    tx: &Transaction<'_>,
    who: i64,
    merchant: &str,
    orders: &[OrderDef],
    owned: &[i64],
) -> Result<Vec<MarketOrder>, StorageError> {
    if orders.is_empty() {
        return Ok(Vec::new());
    }
    let now = now_seconds(tx).await?;
    let mut order_ids: Vec<&str> = Vec::with_capacity(orders.len());
    let mut cycles: Vec<i64> = Vec::with_capacity(orders.len());
    let mut ends_at: Vec<i64> = Vec::with_capacity(orders.len());
    for order in orders {
        let (cycle, ends) = production::order_cycle(now, order.cycle_hours);
        order_ids.push(order.id.as_str());
        cycles.push(cycle);
        ends_at.push(ends);
    }
    let shared_rows = tx
        .query(
            "SELECT m.order_id, m.cycle, m.delivered_lots
             FROM tbg_origins.merchant_order_cycles m
             JOIN unnest($2::text[], $3::bigint[]) AS req(order_id, cycle)
               ON m.order_id = req.order_id AND m.cycle = req.cycle
             WHERE m.world_id = 1 AND m.merchant_id = $1",
            &[&merchant, &order_ids, &cycles],
        )
        .await
        .map_err(statement_failure)?;
    let mut shared_map = std::collections::BTreeMap::new();
    for row in shared_rows {
        let id: String = row.get(0);
        let cycle: i64 = row.get(1);
        let lots: i32 = row.get(2);
        shared_map.insert((id, cycle), lots);
    }
    let mine_rows = tx
        .query(
            "SELECT r.offer_id, r.order_cycle, COALESCE(SUM(r.quantity), 0)::bigint
             FROM tbg_origins.merchant_receipts r
             JOIN unnest($3::text[], $4::bigint[]) AS req(order_id, cycle)
               ON r.offer_id = req.order_id AND r.order_cycle = req.cycle
             WHERE r.world_id = 1 AND r.character_id = $1 AND r.merchant_id = $2
               AND r.kind = 'order'
             GROUP BY r.offer_id, r.order_cycle",
            &[&who, &merchant, &order_ids, &cycles],
        )
        .await
        .map_err(statement_failure)?;
    let mut mine_map = std::collections::BTreeMap::new();
    for row in mine_rows {
        let id: String = row.get(0);
        let cycle: i64 = row.get(1);
        let qty: i64 = row.get(2);
        mine_map.insert((id, cycle), qty);
    }
    let mut out = Vec::with_capacity(orders.len());
    for ((order, owned), (cycle, ends)) in orders
        .iter()
        .zip(owned)
        .zip(cycles.into_iter().zip(ends_at))
    {
        let key = (order.id.clone(), cycle);
        let delivered = shared_map.get(&key).copied().unwrap_or(0);
        let mine = mine_map.get(&key).copied().unwrap_or(0);
        let total = i64::from(order.lots_per_cycle);
        out.push(MarketOrder {
            request: good(&order.request),
            reward_coins: u32::try_from(order.reward_coins).unwrap_or(0),
            rewards: order.reward_items.iter().map(good).collect(),
            lots_left: clamp16(total - i64::from(delivered)),
            lots_per_cycle: clamp16(total),
            mine: clamp16(mine.min(i64::from(order.lots_per_character))),
            mine_limit: clamp16(i64::from(order.lots_per_character)),
            ends_in: u32::try_from((ends - now).max(0)).unwrap_or(u32::MAX),
            owned: clamp16(*owned),
        });
    }
    Ok(out)
}

fn good(part: &tbg_world_backend::content::ItemQty) -> tbg_world_protocol::BarterGood {
    tbg_world_protocol::BarterGood {
        item_id: part.item_id.clone(),
        quantity: u8::try_from(part.qty).unwrap_or(u8::MAX),
    }
}
