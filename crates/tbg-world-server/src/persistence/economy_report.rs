//! The operator's Tupi Coins report (ADR-0036): aggregate supply, issuance, transfers, bank
//! moves and divergences for a period. Aggregates only; no player's balance is listed.

use serde_json::{Value, json};
use tbg_world_backend::pg_store::monetary;

use super::{Database, DatabaseConfig, DatabasePurpose, StorageError, statement_failure};

/// `24h`, `7d` or `all` (the whole history).
pub fn report_window(period: &str) -> Option<&'static str> {
    match period {
        "24h" => Some("24 hours"),
        "7d" => Some("7 days"),
        "all" => Some("1000 years"),
        _ => None,
    }
}

impl Database {
    pub async fn economy_report(
        config: &DatabaseConfig,
        window: &str,
    ) -> Result<Value, StorageError> {
        let client = config.connect(DatabasePurpose::Migrate, None).await?;
        let world = 1i64;
        let state = client
            .query_one(
                "SELECT state, cutover_at::text FROM tbg_origins.monetary_authority WHERE singleton",
                &[],
            )
            .await
            .map_err(statement_failure)?;
        let report = monetary::reconcile(&client, world)
            .await
            .map_err(|_| StorageError::Unavailable)?;
        let issuance: Vec<Value> = client
            .query(
                "SELECT source, COUNT(*)::bigint, COALESCE(SUM(amount), 0)::bigint
                 FROM tbg_origins.monetary_issuance
                 WHERE world_id = $1 AND created_at >= clock_timestamp() - $2::text::interval
                 GROUP BY source ORDER BY source",
                &[&world, &window],
            )
            .await
            .map_err(statement_failure)?
            .iter()
            .map(|row| {
                json!({"source": row.get::<_, String>(0), "events": row.get::<_, i64>(1),
                       "coins": row.get::<_, i64>(2)})
            })
            .collect();
        // Character-to-character moves only: every entry of the transaction is a wallet.
        let transfers = client
            .query_one(
                "SELECT COUNT(DISTINCT t.tx_id)::bigint,
                        COALESCE(SUM(e.delta_amount) FILTER (WHERE e.delta_amount > 0), 0)::bigint
                 FROM tbg_origins.wallet_transactions t JOIN tbg_origins.wallet_entries e USING (tx_id)
                 WHERE t.world_id = $1 AND t.created_at >= clock_timestamp() - $2::text::interval
                   AND NOT EXISTS (SELECT 1 FROM tbg_origins.wallet_entries x
                                   WHERE x.tx_id = t.tx_id AND x.account_kind <> 'Character')",
                &[&world, &window],
            )
            .await
            .map_err(statement_failure)?;
        let bank = client
            .query_one(
                "SELECT COALESCE(SUM(e.delta_amount) FILTER (WHERE e.delta_amount > 0), 0)::bigint,
                        COALESCE(-SUM(e.delta_amount) FILTER (WHERE e.delta_amount < 0), 0)::bigint
                 FROM tbg_origins.wallet_transactions t JOIN tbg_origins.wallet_entries e USING (tx_id)
                 WHERE t.world_id = $1 AND e.account_kind = 'CharacterBank'
                   AND t.created_at >= clock_timestamp() - $2::text::interval",
                &[&world, &window],
            )
            .await
            .map_err(statement_failure)?;
        let divergences: i64 = client
            .query_one(
                "SELECT COUNT(*)::bigint FROM tbg_origins.monetary_divergences
                 WHERE world_id = $1 AND detected_at >= clock_timestamp() - $2::text::interval",
                &[&world, &window],
            )
            .await
            .map_err(statement_failure)?
            .get(0);
        Ok(json!({
            "currency": {"name": "Tupi Coins", "symbol": "TC", "key": "reward_token"},
            "authority": {"state": state.get::<_, String>(0),
                          "cutover_at": state.get::<_, Option<String>>(1)},
            "supply": {
                "minted": report.minted, "migrated": report.migrated,
                "circulating": report.circulating(), "available": report.wallets_available,
                "reserved": report.wallets_reserved, "banked": report.banks,
                "treasuries": report.treasuries,
                "escrow": report.escrow, "burned": report.burned, "fees": report.fees,
                "balanced": report.clean(), "unbalanced_transactions": report.unbalanced_transactions,
                "current_divergences": report.divergences.len(),
            },
            "period": {
                "window": window,
                "issuance_by_source": issuance,
                "transfers": {"count": transfers.get::<_, i64>(0), "coins": transfers.get::<_, i64>(1)},
                "bank": {"deposited": bank.get::<_, i64>(0), "withdrawn": bank.get::<_, i64>(1)},
                "recorded_divergences": divergences,
            },
        }))
    }
}
