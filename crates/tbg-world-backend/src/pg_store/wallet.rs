//! Canonical lock-ordered double-entry SQL wallet ledger and economy reconciliation (`BE005`, `BE013-I01`, `BE25` F3).

use std::collections::BTreeMap;

use tokio_postgres::{GenericClient, Transaction};

use crate::content::{BackendCatalog, BindPolicy, ItemCategory};
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, TimestampMs, Uuid128, WorldId};
use crate::transactions::fingerprint_payload;

use super::receipts::{
    DurableReceiptCheck, check_durable_receipt, enqueue_durable_outbox, record_durable_receipt,
};
use super::{i64_id, map_pg_err, u64_id};

/// Locked snapshot of one `wallet_accounts` row inside an active SQL transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PgWalletRow {
    pub character_id: CharacterId,
    pub available: i64,
    pub reserved: i64,
    pub economy_revision: u64,
}

/// One double-entry posting line targeting `wallet_entries`.
#[derive(Debug, Clone)]
pub struct PgWalletEntry {
    pub account_kind: &'static str,
    pub account_ref: String,
    pub delta_amount: i64,
}

/// Full SQL economic reconciliation report verifying zero drift across PostgreSQL tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlReconciliationReport {
    pub wallet_tx_count: i64,
    pub unbalanced_tx_count: i64,
    pub wallet_mismatch_count: i64,
    pub duplicate_live_instances: i64,
    pub total_character_tokens: i64,
}

/// Locks `wallet_accounts` strictly in ascending `character_id` order (`BE013-I01`, `BE24` §3.2)
/// so concurrent A <-> B transfers/trades/buys are deadlock-free.
pub async fn lock_wallets_canonical(
    tx: &Transaction<'_>,
    world_id: WorldId,
    character_ids: &[CharacterId],
) -> BackendResult<BTreeMap<CharacterId, PgWalletRow>> {
    let mut sorted: Vec<i64> = Vec::with_capacity(character_ids.len());
    for &cid in character_ids {
        sorted.push(i64_id(cid, "character_id")?);
    }
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.is_empty() {
        return Ok(BTreeMap::new());
    }

    let world = i64_id(world_id, "world_id")?;
    let rows = tx
        .query(
            "SELECT character_id, available, reserved, economy_revision
             FROM tbg_origins.wallet_accounts
             WHERE world_id = $1 AND currency_key = 'reward_token'
               AND character_id = ANY($2)
             ORDER BY character_id ASC
             FOR UPDATE",
            &[&world, &sorted],
        )
        .await
        .map_err(|e| map_pg_err("lock wallet_accounts canonically", e))?;

    let mut out = BTreeMap::new();
    for row in rows {
        let cid = u64_id(row.get(0), "character_id")?;
        out.insert(
            cid,
            PgWalletRow {
                character_id: cid,
                available: row.get(1),
                reserved: row.get(2),
                economy_revision: u64_id(row.get(3), "economy_revision")?,
            },
        );
    }
    if out.len() != sorted.len() {
        return Err(BackendError::NotFound(
            "one or more wallet_accounts missing".into(),
        ));
    }
    Ok(out)
}

/// Posts a zero-sum (`SUM(delta_amount) == 0`) double-entry transaction into
/// `wallet_transactions` + `wallet_entries` (`BE005-I01`).
pub async fn post_balanced_entries(
    tx: &Transaction<'_>,
    operation_id: OperationId,
    kind: &str,
    entries: &[PgWalletEntry],
) -> BackendResult<Uuid128> {
    if entries.len() < 2 {
        return Err(BackendError::EconomyInvariantViolation(
            "double-entry wallet posting requires >= 2 entries".into(),
        ));
    }
    let sum: i128 = entries.iter().map(|e| i128::from(e.delta_amount)).sum();
    if sum != 0 {
        return Err(BackendError::EconomyInvariantViolation(format!(
            "unbalanced wallet posting kind={kind} sum={sum}"
        )));
    }
    if entries.iter().any(|e| e.delta_amount == 0) {
        return Err(BackendError::EconomyInvariantViolation(
            "wallet_entries cannot have zero delta_amount".into(),
        ));
    }
    let tx_id = Uuid128::random_v4()?;
    let tx_str = tx_id.to_hyphenated();
    let op_str = operation_id.to_hyphenated();
    tx.execute(
        "INSERT INTO tbg_origins.wallet_transactions (tx_id, operation_id, kind)
         VALUES ($1::text::uuid, $2::text::uuid, $3)",
        &[&tx_str, &op_str, &kind],
    )
    .await
    .map_err(|e| map_pg_err("insert wallet_transactions", e))?;

    for entry in entries {
        tx.execute(
            "INSERT INTO tbg_origins.wallet_entries
                 (tx_id, account_kind, account_ref, delta_amount)
             VALUES ($1::text::uuid, $2, $3, $4)",
            &[
                &tx_str,
                &entry.account_kind,
                &entry.account_ref,
                &entry.delta_amount,
            ],
        )
        .await
        .map_err(|e| map_pg_err("insert wallet_entries", e))?;
    }
    Ok(tx_id)
}

/// Updates one locked `wallet_accounts` row (`available`, `reserved`, `economy_revision + 1`).
pub async fn update_wallet_balances(
    tx: &Transaction<'_>,
    world_id: WorldId,
    character_id: CharacterId,
    new_available: i64,
    new_reserved: i64,
) -> BackendResult<()> {
    if new_available < 0 || new_reserved < 0 {
        return Err(BackendError::EconomyInvariantViolation(
            "negative wallet balance rejected".into(),
        ));
    }
    let world = i64_id(world_id, "world_id")?;
    let cid = i64_id(character_id, "character_id")?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.wallet_accounts
             SET available = $3,
                 reserved = $4,
                 economy_revision = economy_revision + 1,
                 updated_at = clock_timestamp()
             WHERE world_id = $1 AND character_id = $2 AND currency_key = 'reward_token'",
            &[&world, &cid, &new_available, &new_reserved],
        )
        .await
        .map_err(|e| map_pg_err("update wallet_accounts", e))?;
    if updated != 1 {
        return Err(BackendError::NotFound(format!(
            "wallet_accounts {world_id}/{character_id}"
        )));
    }
    Ok(())
}

/// Idempotently credits `amount` from `SystemMint` to `character_id` inside one SQL tx.
pub async fn credit_from_mint_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    character_id: CharacterId,
    amount: i64,
    kind: &str,
    actor_id: &str,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<i64> {
    if amount <= 0 {
        return Err(BackendError::InvalidInput(
            "credit amount must be > 0".into(),
        ));
    }
    let fp = fingerprint_payload(
        "wallet_credit_mint",
        &(world_id, character_id, amount, kind),
    )?;
    if let DurableReceiptCheck::Replay(json) =
        check_durable_receipt(tx, actor_id, operation_id, fp, now_ms).await?
    {
        return serde_json::from_str(&json)
            .map_err(|e| BackendError::InvalidState(format!("decode mint replay: {e}")));
    }

    let wallets = lock_wallets_canonical(tx, world_id, &[character_id]).await?;
    let w = wallets[&character_id];
    let next_avail = w
        .available
        .checked_add(amount)
        .ok_or_else(|| BackendError::EconomyInvariantViolation("wallet overflow".into()))?;
    post_balanced_entries(
        tx,
        operation_id,
        kind,
        &[
            PgWalletEntry {
                account_kind: "SystemMint",
                account_ref: "system".to_string(),
                delta_amount: -amount,
            },
            PgWalletEntry {
                account_kind: "Character",
                account_ref: format!("char:{character_id}"),
                delta_amount: amount,
            },
        ],
    )
    .await?;
    update_wallet_balances(tx, world_id, character_id, next_avail, w.reserved).await?;
    record_durable_receipt(tx, operation_id, actor_id, kind, fp, &next_avail).await?;
    enqueue_durable_outbox(
        tx,
        operation_id,
        "wallet_credit",
        &serde_json::json!({
            "character_id": character_id,
            "amount": amount,
            "kind": kind,
            "available": next_avail
        }),
    )
    .await?;
    Ok(next_avail)
}

/// Deadlock-free canonical-lock transfer between two characters (`from` -> `to`).
pub async fn transfer_between_characters_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    from: CharacterId,
    to: CharacterId,
    amount: i64,
    kind: &str,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<()> {
    if from == to {
        return Err(BackendError::SelfActionForbidden(
            "cannot transfer to self".into(),
        ));
    }
    if amount <= 0 {
        return Err(BackendError::InvalidInput("amount must be > 0".into()));
    }
    let actor = format!("char:{from}");
    let fp = fingerprint_payload("wallet_transfer", &(world_id, from, to, amount, kind))?;
    if let DurableReceiptCheck::Replay(_) =
        check_durable_receipt(tx, &actor, operation_id, fp, now_ms).await?
    {
        return Ok(());
    }
    let wallets = lock_wallets_canonical(tx, world_id, &[from, to]).await?;
    let wf = wallets[&from];
    let wt = wallets[&to];
    if wf.available < amount {
        return Err(BackendError::InsufficientFunds {
            required: amount,
            available: wf.available,
        });
    }
    post_balanced_entries(
        tx,
        operation_id,
        kind,
        &[
            PgWalletEntry {
                account_kind: "Character",
                account_ref: format!("char:{from}"),
                delta_amount: -amount,
            },
            PgWalletEntry {
                account_kind: "Character",
                account_ref: format!("char:{to}"),
                delta_amount: amount,
            },
        ],
    )
    .await?;
    update_wallet_balances(tx, world_id, from, wf.available - amount, wf.reserved).await?;
    update_wallet_balances(tx, world_id, to, wt.available + amount, wt.reserved).await?;
    record_durable_receipt(tx, operation_id, &actor, kind, fp, &true).await?;
    Ok(())
}

/// Migrator-only upsert syncing `BackendCatalog.items` into `tbg_origins.item_definitions`
/// (including `bind_policy` from `1006`) and recording `content_revisions` when absent.
pub async fn sync_catalog_definitions_migrator(
    tx: &Transaction<'_>,
    catalog: &BackendCatalog,
    actor_id: &str,
) -> BackendResult<usize> {
    let rev = i32::try_from(catalog.revision)
        .map_err(|_| BackendError::InvalidInput("revision exceeds int4".into()))?;
    for item in catalog.items.values() {
        let cat_str = match item.category {
            ItemCategory::Resource => "Resource",
            ItemCategory::Consumable => "Consumable",
            ItemCategory::Equipment => "Equipment",
            ItemCategory::Weapon => "Weapon",
            ItemCategory::MountGear => "MountGear",
            ItemCategory::QuestItem => "QuestItem",
            ItemCategory::CurrencyItem => "CurrencyItem",
            ItemCategory::RareCollectible => "RareCollectible",
        };
        let bind_str = match item.bind_policy {
            BindPolicy::None => "None",
            BindPolicy::BindOnPickup => "BindOnPickup",
            BindPolicy::BindOnEquip => "BindOnEquip",
        };
        let max_stack = i32::try_from(item.max_stack).unwrap_or(1);
        let max_dur = i32::try_from(item.max_durability).unwrap_or(0);
        tx.execute(
            "INSERT INTO tbg_origins.item_definitions
                 (item_id, category, stackable, max_stack, max_durability, catalog_revision, bind_policy)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (item_id) DO UPDATE
               SET category = EXCLUDED.category,
                   stackable = EXCLUDED.stackable,
                   max_stack = EXCLUDED.max_stack,
                   max_durability = EXCLUDED.max_durability,
                   catalog_revision = EXCLUDED.catalog_revision,
                   bind_policy = EXCLUDED.bind_policy",
            &[
                &item.id,
                &cat_str,
                &item.stackable,
                &max_stack,
                &max_dur,
                &rev,
                &bind_str,
            ],
        )
        .await
        .map_err(|e| map_pg_err("upsert item_definitions", e))?;
    }

    // Ensure the catalog revision is registered as Active if no Active revision exists yet.
    let active_exists: bool = tx
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM tbg_origins.content_revisions WHERE status = 'Active')",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("check active content_revisions", e))?
        .get(0);
    if !active_exists {
        tx.execute(
            "INSERT INTO tbg_origins.content_revisions
                 (revision, bundle_sha256, status, actor_id, activated_at)
             VALUES ($1, $2, 'Active', $3, clock_timestamp())
             ON CONFLICT (revision) DO UPDATE
               SET status = 'Active', activated_at = clock_timestamp()",
            &[&rev, &catalog.bundle_sha256.as_slice(), &actor_id],
        )
        .await
        .map_err(|e| map_pg_err("seed active content_revisions", e))?;
    }
    Ok(catalog.items.len())
}

/// Runs full double-entry & single-occupancy reconciliation directly against PostgreSQL.
pub async fn reconcile_sql(
    client: &(impl GenericClient + Sync),
    world_id: WorldId,
) -> BackendResult<SqlReconciliationReport> {
    let world = i64_id(world_id, "world_id")?;
    let mount_slots: bool = client
        .query_one(
            "SELECT to_regclass('tbg_origins.mount_equipment_slots') IS NOT NULL",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("inspect mount equipment schema", e))?
        .get(0);
    let mounted_instances = if mount_slots {
        "UNION ALL SELECT instance_id FROM tbg_origins.mount_equipment_slots WHERE world_id = $1"
    } else {
        ""
    };
    let row = client
        .query_one(
            &format!("SELECT
                (SELECT count(*) FROM tbg_origins.wallet_transactions),
                (SELECT count(*) FROM (
                    SELECT tx_id FROM tbg_origins.wallet_entries
                    GROUP BY tx_id HAVING SUM(delta_amount) <> 0
                ) u),
                (SELECT count(*) FROM tbg_origins.wallet_accounts w
                 LEFT JOIN (
                    SELECT account_ref, COALESCE(SUM(delta_amount), 0)::bigint AS ledger_sum
                    FROM tbg_origins.wallet_entries
                    WHERE account_kind = 'Character'
                    GROUP BY account_ref
                 ) e ON e.account_ref = ('char:' || w.character_id::text)
                 WHERE w.world_id = $1
                   AND (w.available + w.reserved) <> COALESCE(e.ledger_sum, 0)),
                (SELECT count(*) FROM (
                    SELECT instance_id FROM (
                        SELECT instance_id FROM tbg_origins.inventory_slots WHERE world_id = $1 AND instance_id IS NOT NULL
                        UNION ALL
                        SELECT instance_id FROM tbg_origins.equipment_slots WHERE world_id = $1
                        {mounted_instances}
                        UNION ALL
                        SELECT instance_id FROM tbg_origins.storage_slots WHERE world_id = $1 AND instance_id IS NOT NULL
                        UNION ALL
                        SELECT instance_id FROM tbg_origins.pending_rewards WHERE world_id = $1 AND claimed_at IS NULL AND instance_id IS NOT NULL
                        UNION ALL
                        SELECT instance_id FROM tbg_origins.market_escrow WHERE state = 'Held' AND instance_id IS NOT NULL
                        UNION ALL
                        SELECT attached_instance_id AS instance_id FROM tbg_origins.mail_messages WHERE world_id = $1 AND claimed_at IS NULL AND refunded_at IS NULL AND attached_instance_id IS NOT NULL
                    ) live
                    GROUP BY instance_id HAVING count(*) > 1
                ) dup),
                (SELECT COALESCE(SUM(available + reserved), 0)::bigint
                 FROM tbg_origins.wallet_accounts WHERE world_id = $1)"),
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("reconcile sql economy", e))?;

    let report = SqlReconciliationReport {
        wallet_tx_count: row.get(0),
        unbalanced_tx_count: row.get(1),
        wallet_mismatch_count: row.get(2),
        duplicate_live_instances: row.get(3),
        total_character_tokens: row.get(4),
    };
    if report.unbalanced_tx_count != 0
        || report.wallet_mismatch_count != 0
        || report.duplicate_live_instances != 0
    {
        return Err(BackendError::EconomyInvariantViolation(format!(
            "SQL reconciliation failed: unbalanced={}, wallet_mismatch={}, duplicate_instances={}",
            report.unbalanced_tx_count,
            report.wallet_mismatch_count,
            report.duplicate_live_instances
        )));
    }
    Ok(report)
}
