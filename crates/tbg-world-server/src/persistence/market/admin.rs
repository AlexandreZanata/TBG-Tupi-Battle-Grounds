//! The operator's merchant report and explicit interventions (ECO02): stock, treasury, trade
//! volume, refusals, restocks, funding and both reconciliations. Aggregates only.
use super::seed;
use crate::persistence::{
    Database, DatabaseConfig, DatabasePurpose, StorageError, commit_failure, statement_failure,
};
use serde_json::{Value, json};
use tbg_world_backend::pg_store::monetary;
use tokio_postgres::GenericClient;

/// Stock rows that disagree with their seed, restock, production (ECO07) and trade history.
const STOCK_VS_HISTORY: &str = "
    WITH events AS (
        SELECT merchant_id, item_id, SUM(delta)::bigint AS d FROM tbg_origins.merchant_stock_events
        WHERE world_id = 1 GROUP BY merchant_id, item_id),
    trades AS (
        SELECT r.merchant_id, u.item AS item_id, SUM(-u.delta)::bigint AS d
        FROM tbg_origins.merchant_receipts r, unnest(r.items, r.item_deltas) AS u(item, delta)
        WHERE r.world_id = 1 GROUP BY r.merchant_id, u.item)
    SELECT s.shop_id || ':' || s.item_id, s.remaining_stock::bigint,
           (COALESCE(e.d, 0) + COALESCE(t.d, 0) + s.produced_total)::bigint
    FROM tbg_origins.npc_shop_stock s
    LEFT JOIN events e ON e.merchant_id = s.shop_id AND e.item_id = s.item_id
    LEFT JOIN trades t ON t.merchant_id = s.shop_id AND t.item_id = s.item_id
    WHERE s.world_id = 1 AND s.maximum_stock IS NOT NULL
      AND s.remaining_stock <> COALESCE(e.d, 0) + COALESCE(t.d, 0) + s.produced_total";

/// `(stock row, actual, expected from history)` for every disagreement.
async fn stock_divergences(
    client: &(impl GenericClient + Sync),
) -> Result<Vec<(String, i64, i64)>, StorageError> {
    Ok(client
        .query(STOCK_VS_HISTORY, &[])
        .await
        .map_err(statement_failure)?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect())
}

async fn rows(
    client: &(impl GenericClient + Sync),
    sql: &str,
    merchant: &str,
    window: &str,
) -> Result<Vec<tokio_postgres::Row>, StorageError> {
    client
        .query(sql, &[&merchant, &window])
        .await
        .map_err(statement_failure)
}

async fn merchant(
    client: &(impl GenericClient + Sync),
    id: &str,
    window: &str,
) -> Result<Value, StorageError> {
    let head = client
        .query_one(
            "SELECT service_id, owner_type, treasury, price_revision, region_id
             FROM tbg_origins.merchants WHERE world_id = 1 AND merchant_id = $1",
            &[&id],
        )
        .await
        .map_err(statement_failure)?;
    let stock: Vec<Value> = client
        .query(
            "SELECT item_id, remaining_stock, maximum_stock, production_per_hour,
                    production_capacity, production_enabled, produced_total, produced_at::text
             FROM tbg_origins.npc_shop_stock
             WHERE world_id = 1 AND shop_id = $1 AND maximum_stock IS NOT NULL ORDER BY item_id",
            &[&id],
        )
        .await
        .map_err(statement_failure)?
        .iter()
        .map(|r| {
            json!({
                "item": r.get::<_, String>(0), "stock": r.get::<_, i32>(1),
                "maximum": r.get::<_, i32>(2), "per_hour": r.get::<_, i32>(3),
                "capacity": r.get::<_, i32>(4), "enabled": r.get::<_, bool>(5),
                "produced_total": r.get::<_, i64>(6), "produced_at": r.get::<_, Option<String>>(7),
            })
        })
        .collect();
    // Quantities from the merchant's side: bought from players, sold to players.
    let flows: Vec<Value> = rows(client,
        "SELECT u.item, SUM(GREATEST(-u.delta, 0))::bigint, SUM(GREATEST(u.delta, 0))::bigint
         FROM tbg_origins.merchant_receipts r, unnest(r.items, r.item_deltas) AS u(item, delta)
         WHERE r.world_id = 1 AND r.merchant_id = $1
           AND r.created_at >= clock_timestamp() - $2::text::interval
         GROUP BY u.item ORDER BY u.item", id, window).await?
        .iter()
        .map(|r| json!({"item": r.get::<_, String>(0), "bought_from_players": r.get::<_, i64>(1), "sold_to_players": r.get::<_, i64>(2)}))
        .collect();
    let volume = rows(client,
        "SELECT kind, COUNT(*)::bigint, COALESCE(SUM(abs(coins)), 0)::bigint
         FROM tbg_origins.merchant_receipts
         WHERE world_id = 1 AND merchant_id = $1 AND created_at >= clock_timestamp() - $2::text::interval
         GROUP BY kind ORDER BY kind", id, window).await?;
    let volume: Vec<Value> = volume
        .iter()
        .map(|r| json!({"kind": r.get::<_, String>(0), "operations": r.get::<_, i64>(1), "coins": r.get::<_, i64>(2)}))
        .collect();
    let refused: Vec<Value> = rows(client,
        "SELECT reason, SUM(count)::bigint FROM tbg_origins.merchant_rejections
         WHERE world_id = 1 AND merchant_id = $1 AND day >= (clock_timestamp() - $2::text::interval)::date
         GROUP BY reason ORDER BY reason", id, window).await?
        .iter()
        .map(|r| json!({"reason": r.get::<_, String>(0), "count": r.get::<_, i64>(1)}))
        .collect();
    let restocks: Vec<Value> = rows(client,
        "SELECT event_key, item_id, delta, reason FROM tbg_origins.merchant_stock_events
         WHERE world_id = 1 AND merchant_id = $1 AND created_at >= clock_timestamp() - $2::text::interval
         ORDER BY created_at", id, window).await?
        .iter()
        .map(|r| json!({"key": r.get::<_, String>(0), "item": r.get::<_, String>(1), "delta": r.get::<_, i32>(2), "reason": r.get::<_, String>(3)}))
        .collect();
    let funding: Vec<Value> = rows(client,
        "SELECT event_key, amount, reason FROM tbg_origins.monetary_issuance
         WHERE world_id = 1 AND beneficiary_account = 'merchant:' || $1
           AND created_at >= clock_timestamp() - $2::text::interval ORDER BY created_at", id, window).await?
        .iter()
        .map(|r| json!({"key": r.get::<_, String>(0), "coins": r.get::<_, i64>(1), "reason": r.get::<_, String>(2)}))
        .collect();
    Ok(json!({
        "merchant": id, "service": head.get::<_, String>(0), "owner": head.get::<_, String>(1),
        "treasury": head.get::<_, i64>(2), "price_revision": head.get::<_, i32>(3),
        "stock": stock, "flows": flows, "volume": volume, "refused": refused,
        "stock_events": restocks, "funding": funding,
    }))
}

impl Database {
    pub async fn merchant_report(
        config: &DatabaseConfig,
        window: &str,
    ) -> Result<Value, StorageError> {
        let client = config.connect(DatabasePurpose::Migrate, None).await?;
        let ids: Vec<String> = client
            .query(
                "SELECT merchant_id FROM tbg_origins.merchants WHERE world_id = 1 ORDER BY merchant_id",
                &[],
            )
            .await
            .map_err(statement_failure)?
            .iter()
            .map(|r| r.get(0))
            .collect();
        let mut merchants = Vec::with_capacity(ids.len());
        for id in &ids {
            merchants.push(merchant(&client, id, window).await?);
        }
        let ledger = monetary::reconcile(&client, 1)
            .await
            .map_err(|_| StorageError::Unavailable)?;
        let treasury: Vec<Value> = ledger
            .divergences
            .iter()
            .filter(|d| d.kind == "treasury_vs_ledger")
            .map(|d| json!({"account": d.account_ref, "materialized": d.expected, "ledger": d.actual}))
            .collect();
        let stock: Vec<Value> = stock_divergences(&client)
            .await?
            .into_iter()
            .map(|(row, actual, expected)| json!({"stock": row, "actual": actual, "expected": expected}))
            .collect();
        Ok(json!({
            "merchants": merchants,
            "treasuries": ledger.treasuries,
            "divergences": {"treasury_vs_ledger": treasury, "stock_vs_history": stock},
        }))
    }

    /// Explicit, capped, idempotent treasury funding by the operator.
    pub async fn fund_merchant(
        config: &DatabaseConfig,
        merchant: &str,
        amount: i64,
        key: &str,
        reason: &str,
    ) -> Result<bool, StorageError> {
        let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
        let tx = client.transaction().await.map_err(statement_failure)?;
        let applied =
            seed::fund(&tx, merchant, amount, &format!("operator:{key}"), reason, 0).await?;
        tx.commit().await.map_err(commit_failure)?;
        Ok(applied)
    }

    /// Explicit, bounded, idempotent restock by the operator.
    pub async fn restock_merchant(
        config: &DatabaseConfig,
        merchant: &str,
        item: &str,
        quantity: i32,
        key: &str,
    ) -> Result<bool, StorageError> {
        let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
        let tx = client.transaction().await.map_err(statement_failure)?;
        let applied =
            seed::restock(&tx, merchant, item, quantity, &format!("operator:{key}")).await?;
        tx.commit().await.map_err(commit_failure)?;
        Ok(applied)
    }
}
