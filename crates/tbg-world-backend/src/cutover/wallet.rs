//! Migrate frozen preview balances to the BE25 double-entry ledger exactly once per character.

use super::deterministic_op_id;
use crate::error::BackendResult;
use crate::ids::WorldId;
use crate::pg_store::{
    i64_id, map_pg_err,
    wallet::{PgWalletEntry, post_balanced_entries},
};
use tokio_postgres::Transaction;

#[derive(Default)]
pub struct WalletBackfill {
    pub wallets_created: u64,
    pub balances_backfilled: u64,
    pub tokens_backfilled: i64,
}

pub async fn migrate_preview_wallets(
    tx: &Transaction<'_>,
    world_id: WorldId,
) -> BackendResult<WalletBackfill> {
    let world = i64_id(world_id, "world_id")?;
    let preview_wallets = tx
        .query(
            "SELECT cb.character_id, cb.balance, cb.economy_revision
             FROM tbg_origins.character_balances cb
             WHERE cb.world_id = $1 AND cb.currency_key = 'reward_token'
             ORDER BY cb.character_id ASC FOR UPDATE",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("read preview character_balances", e))?;

    let mut wallets_created = 0u64;
    let mut balances_backfilled = 0u64;
    let mut tokens_backfilled = 0i64;
    for row in preview_wallets {
        let char_i64: i64 = row.get(0);
        let preview_bal: i64 = row.get(1);
        let preview_revision: i64 = row.get(2);
        let created = tx
            .execute(
                "INSERT INTO tbg_origins.wallet_accounts
                     (world_id, character_id, currency_key, available, reserved, economy_revision)
                 VALUES ($1, $2, 'reward_token', 0, 0, $3)
                 ON CONFLICT (world_id, character_id, currency_key) DO NOTHING",
                &[&world, &char_i64, &preview_revision],
            )
            .await
            .map_err(|e| map_pg_err("ensure wallet_accounts row", e))?;
        wallets_created += created;

        if preview_bal > 0 {
            let op_id = deterministic_op_id("preview_migration", world_id, char_i64);
            let op_str = op_id.to_hyphenated();
            let already_migrated: bool = tx
                .query_one(
                    "SELECT EXISTS (
                         SELECT 1 FROM tbg_origins.wallet_transactions
                         WHERE operation_id = $1::text::uuid AND kind = 'preview_migration'
                     )",
                    &[&op_str],
                )
                .await
                .map_err(|e| map_pg_err("check preview_migration posting", e))?
                .get(0);
            if !already_migrated {
                post_balanced_entries(
                    tx,
                    op_id,
                    "preview_migration",
                    &[
                        PgWalletEntry {
                            account_kind: "SystemMint",
                            account_ref: "preview_migration".to_string(),
                            delta_amount: -preview_bal,
                        },
                        PgWalletEntry {
                            account_kind: "Character",
                            account_ref: format!("char:{char_i64}"),
                            delta_amount: preview_bal,
                        },
                    ],
                )
                .await?;
                tx.execute(
                    "UPDATE tbg_origins.wallet_accounts
                     SET available = available + $3,
                         economy_revision = economy_revision + 1,
                         updated_at = clock_timestamp()
                     WHERE world_id = $1 AND character_id = $2 AND currency_key = 'reward_token'",
                    &[&world, &char_i64, &preview_bal],
                )
                .await
                .map_err(|e| map_pg_err("credit backfilled wallet_accounts", e))?;
                balances_backfilled += 1;
                tokens_backfilled += preview_bal;
            }
        }
    }

    Ok(WalletBackfill {
        wallets_created,
        balances_backfilled,
        tokens_backfilled,
    })
}
