//! Idempotent preview-to-backend database cutover (`--dry-run` / `--apply`) with before/after reconciliation (`BE25` F4).

use serde::{Deserialize, Serialize};
use tokio_postgres::Client;

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{Uuid128, WorldId, sha256_bytes};
use crate::pg_store::accounts::create_character_tx;
use crate::pg_store::wallet::{
    PgWalletEntry, SqlReconciliationReport, post_balanced_entries, reconcile_sql,
    sync_catalog_definitions_migrator,
};
use crate::pg_store::{begin_guarded_tx, i64_id, map_pg_err};

/// Execution options for [`run_cutover`].
#[derive(Debug, Clone)]
pub struct CutoverOptions {
    pub world_id: WorldId,
    pub apply: bool,
    pub provision_bots: u32,
    pub actor_id: String,
    pub bot_password_hash: String,
}

impl Default for CutoverOptions {
    fn default() -> Self {
        Self {
            world_id: 1,
            apply: false,
            provision_bots: 0,
            actor_id: "cutover_migrator".to_string(),
            // Valid non-interactive Argon2id placeholder for bot accounts unless overridden.
            bot_password_hash:
                "$argon2id$v=19$m=19456,t=2,p=1$Ym90X3NhbHRfMjAyNg$Ym90X2hhc2hfMjAyNg".to_string(),
        }
    }
}

/// Snapshot of preview vs backend parity before or after cutover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverParitySnapshot {
    pub total_characters: i64,
    pub owned_characters: i64,
    pub unclaimed_preview_characters: i64,
    pub preview_balance_total: i64,
    pub wallet_balance_total: i64,
    pub preview_xp_total: i64,
    pub progression_xp_total: i64,
    pub registered_regions: Vec<String>,
    pub ownership_regions: Vec<String>,
    pub unbalanced_wallet_txs: i64,
    pub wallet_ledger_mismatches: i64,
}

/// Structured report emitted by `tbg-backend-admin cutover --dry-run|--apply`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverReport {
    pub mode: String,
    pub world_id: WorldId,
    pub before: CutoverParitySnapshot,
    pub after: CutoverParitySnapshot,
    pub wallets_created: u64,
    pub balances_backfilled: u64,
    pub tokens_backfilled: i64,
    pub progression_backfilled: u64,
    pub regions_seeded: u64,
    pub items_synced: usize,
    pub bots_provisioned: u32,
}

fn deterministic_op_id(domain: &str, world_id: WorldId, id: i64) -> Uuid128 {
    let input = format!("TBG-ORIGINS-CUTOVER:{domain}:{world_id}:{id}");
    let digest = sha256_bytes(input.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid128(bytes)
}

async fn read_parity_snapshot(
    tx: &tokio_postgres::Transaction<'_>,
    world_id: WorldId,
) -> BackendResult<CutoverParitySnapshot> {
    let world = i64_id(world_id, "world_id")?;
    let counts = tx
        .query_one(
            "SELECT
                (SELECT count(*) FROM tbg_origins.characters WHERE world_id = $1),
                (SELECT count(*) FROM tbg_origins.account_characters WHERE world_id = $1),
                (SELECT COALESCE(SUM(balance), 0)::bigint FROM tbg_origins.character_balances WHERE world_id = $1),
                (SELECT COALESCE(SUM(available + reserved), 0)::bigint FROM tbg_origins.wallet_accounts WHERE world_id = $1),
                (SELECT COALESCE(SUM(experience), 0)::bigint FROM tbg_origins.character_locations WHERE world_id = $1),
                (SELECT COALESCE(SUM(xp), 0)::bigint FROM tbg_origins.character_progression WHERE world_id = $1)",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("read cutover parity counts", e))?;
    let total_characters: i64 = counts.get(0);
    let owned_characters: i64 = counts.get(1);

    let registered_regions: Vec<String> = tx
        .query(
            "SELECT region_content_id FROM tbg_origins.regions
             WHERE world_id = $1 ORDER BY region_id ASC",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("read registered regions", e))?
        .into_iter()
        .map(|r| r.get(0))
        .collect();

    let ownership_regions: Vec<String> = tx
        .query(
            "SELECT region_content_id FROM tbg_origins.region_ownership
             WHERE world_id = $1 ORDER BY region_content_id ASC",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("read region_ownership", e))?
        .into_iter()
        .map(|r| r.get(0))
        .collect();

    let recon: SqlReconciliationReport = reconcile_sql(tx, world_id).await?;
    Ok(CutoverParitySnapshot {
        total_characters,
        owned_characters,
        unclaimed_preview_characters: total_characters.saturating_sub(owned_characters),
        preview_balance_total: counts.get(2),
        wallet_balance_total: counts.get(3),
        preview_xp_total: counts.get(4),
        progression_xp_total: counts.get(5),
        registered_regions,
        ownership_regions,
        unbalanced_wallet_txs: recon.unbalanced_tx_count,
        wallet_ledger_mismatches: recon.wallet_mismatch_count,
    })
}

/// Executes preview-to-backend cutover inside one guarded transaction.
///
/// When `options.apply == false` (`--dry-run`), runs all steps and reconciliation inside the
/// transaction and rolls back so the database is untouched while still proving parity.
pub async fn run_cutover(
    client: &mut Client,
    catalog: &BackendCatalog,
    options: &CutoverOptions,
) -> BackendResult<CutoverReport> {
    let world = i64_id(options.world_id, "world_id")?;
    let tx = begin_guarded_tx(client).await?;

    let before = read_parity_snapshot(&tx, options.world_id).await?;

    // Verify every backend catalog region exists in tbg_origins.regions (Decision 3).
    for expected_region in catalog.known_regions() {
        if !before.registered_regions.contains(&expected_region) {
            return Err(BackendError::DeploymentRejected(format!(
                "backend catalog region {expected_region:?} is not registered in tbg_origins.regions"
            )));
        }
    }

    // 1. Sync item_definitions (including bind_policy) and active content_revisions.
    let items_synced = sync_catalog_definitions_migrator(&tx, catalog, &options.actor_id).await?;

    // 2. Seed initial region_ownership rows for every registered region (`worker-a`, gen 1).
    let mut regions_seeded = 0u64;
    for region_key in &before.registered_regions {
        let inserted = tx
            .execute(
                "INSERT INTO tbg_origins.region_ownership
                     (world_id, region_content_id, owner_worker_id, owner_generation, state, lease_expires_at)
                 VALUES ($1, $2, 'worker-a', 1, 'Active', clock_timestamp() + interval '15 seconds')
                 ON CONFLICT (world_id, region_content_id) DO NOTHING",
                &[&world, region_key],
            )
            .await
            .map_err(|e| map_pg_err("seed region_ownership", e))?;
        regions_seeded += inserted;
    }

    // 3. Currency cutover (Decision 1): idempotent backfill from character_balances into
    //    wallet_accounts with balanced double-entry postings (kind = "preview_migration").
    //    character_balances stays frozen (no DROP).
    let preview_wallets = tx
        .query(
            "SELECT cb.character_id, cb.balance
             FROM tbg_origins.character_balances cb
             WHERE cb.world_id = $1 AND cb.currency_key = 'reward_token'
             ORDER BY cb.character_id ASC",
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
        let created = tx
            .execute(
                "INSERT INTO tbg_origins.wallet_accounts
                     (world_id, character_id, currency_key, available, reserved, economy_revision)
                 VALUES ($1, $2, 'reward_token', 0, 0, 1)
                 ON CONFLICT (world_id, character_id, currency_key) DO NOTHING",
                &[&world, &char_i64],
            )
            .await
            .map_err(|e| map_pg_err("ensure wallet_accounts row", e))?;
        wallets_created += created;

        if preview_bal > 0 {
            let op_id = deterministic_op_id("preview_migration", options.world_id, char_i64);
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
                    &tx,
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

    // 4. XP cutover (Decision 2): idempotent copy from character_locations.experience
    //    into character_progression.xp + starter mount row.
    let starter_mount = catalog
        .progression
        .mounts
        .first()
        .map_or("raptor_forest", |m| m.species_id.as_str());
    let xp_rows = tx
        .query(
            "SELECT l.character_id, l.experience, r.region_content_id
             FROM tbg_origins.character_locations l
             JOIN tbg_origins.regions r
               ON r.world_id = l.world_id AND r.region_id = l.region_id
             WHERE l.world_id = $1
             ORDER BY l.character_id ASC",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("read preview character experience", e))?;

    let mut progression_backfilled = 0u64;
    for row in xp_rows {
        let char_i64: i64 = row.get(0);
        let exp: i64 = row.get(1);
        let region_key: String = row.get(2);
        let level = i32::try_from(
            catalog
                .level_for_xp(u64::try_from(exp.max(0)).unwrap_or(0))
                .level,
        )
        .unwrap_or(1);
        let affected = tx
            .execute(
                "INSERT INTO tbg_origins.character_progression
                     (world_id, character_id, level, xp, active_mount_id, respawn_region_content_id)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 ON CONFLICT (world_id, character_id) DO UPDATE
                   SET xp = GREATEST(tbg_origins.character_progression.xp, EXCLUDED.xp),
                       level = GREATEST(tbg_origins.character_progression.level, EXCLUDED.level),
                       updated_at = clock_timestamp()
                 WHERE tbg_origins.character_progression.xp < EXCLUDED.xp",
                &[&world, &char_i64, &level, &exp, &starter_mount, &region_key],
            )
            .await
            .map_err(|e| map_pg_err("backfill character_progression", e))?;
        progression_backfilled += affected;

        tx.execute(
            "INSERT INTO tbg_origins.character_mounts
                 (world_id, character_id, mount_id, species_id, evolution_stage, mount_xp)
             VALUES ($1, $2, $3, $3, 0, $4)
             ON CONFLICT (world_id, character_id, mount_id) DO NOTHING",
            &[&world, &char_i64, &starter_mount, &exp],
        )
        .await
        .map_err(|e| map_pg_err("seed starter character_mounts", e))?;
    }

    // 5. Optional dedicated bot account provisioning (Decision 4).
    let mut bots_provisioned = 0u32;
    for idx in 1..=options.provision_bots {
        let username = format!("bot_load_{idx:03}");
        let existing = tx
            .query_opt(
                "SELECT account_id FROM tbg_origins.accounts WHERE lower(username) = lower($1)",
                &[&username],
            )
            .await
            .map_err(|e| map_pg_err("check bot account", e))?;
        if existing.is_some() {
            continue;
        }
        let acc_i64: i64 = tx
            .query_one(
                "INSERT INTO tbg_origins.accounts (username, email, password_hash)
                 VALUES ($1, NULL, $2) RETURNING account_id",
                &[&username, &options.bot_password_hash],
            )
            .await
            .map_err(|e| map_pg_err("insert bot account", e))?
            .get(0);
        let acc_id = u64::try_from(acc_i64).unwrap_or(1);
        let op_id = deterministic_op_id("bot_provision", options.world_id, i64::from(idx));
        let display = format!("BotScout{idx:03}");
        create_character_tx(
            &tx,
            options.world_id,
            acc_id,
            &display,
            "capital",
            "starter-mount",
            starter_mount,
            op_id,
            1_000,
        )
        .await?;
        bots_provisioned += 1;
    }

    let after = read_parity_snapshot(&tx, options.world_id).await?;
    if after.wallet_balance_total < after.preview_balance_total
        || after.progression_xp_total < after.preview_xp_total
    {
        return Err(BackendError::EconomyInvariantViolation(
            "cutover post-reconciliation parity check failed".into(),
        ));
    }

    if options.apply {
        tx.commit()
            .await
            .map_err(|e| map_pg_err("commit cutover", e))?;
    } else {
        tx.rollback()
            .await
            .map_err(|e| map_pg_err("rollback dry-run cutover", e))?;
    }

    Ok(CutoverReport {
        mode: if options.apply {
            "apply".to_string()
        } else {
            "dry-run".to_string()
        },
        world_id: options.world_id,
        before,
        after,
        wallets_created,
        balances_backfilled,
        tokens_backfilled,
        progression_backfilled,
        regions_seeded,
        items_synced,
        bots_provisioned,
    })
}
