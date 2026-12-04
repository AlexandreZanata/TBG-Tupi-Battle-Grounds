//! Reconciliation of the Tupi Coins supply and the one-time cutover to the ledger authority.
//!
//! Every entry sums to zero, so the coins ever minted equal the coins owners hold (wallets,
//! reservations, banks, escrow) plus the coins retired (burned or taken as system fees).
//! A gap is recorded for investigation; reconciliation never mints to close it.

use serde_json::json;
use tokio_postgres::{GenericClient, Transaction};

use super::{Authority, Operation, authority, bank_ref, begin, post};
use crate::error::{BackendError, BackendResult};
use crate::ids::{Uuid128, sha256_bytes};
use crate::pg_store::map_pg_err;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Divergence {
    pub kind: String,
    pub account_ref: String,
    pub expected: i64,
    pub actual: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MonetaryReport {
    pub world: i64,
    /// Coins ever created, including the migration of historical balances.
    pub minted: i64,
    /// Of which: historical balances moved into the ledger, not new economic issuance.
    pub migrated: i64,
    pub burned: i64,
    pub fees: i64,
    pub escrow: i64,
    pub wallets_available: i64,
    pub wallets_reserved: i64,
    pub banks: i64,
    /// Coins held by merchants (ECO02), owned money like a wallet.
    pub treasuries: i64,
    pub unbalanced_transactions: i64,
    pub divergences: Vec<Divergence>,
}

impl MonetaryReport {
    /// Money that belongs to someone, counted once even while it is reserved.
    pub fn circulating(&self) -> i64 {
        self.wallets_available + self.wallets_reserved + self.banks + self.treasuries + self.escrow
    }

    /// The supply equation holds and nothing diverges.
    pub fn clean(&self) -> bool {
        self.unbalanced_transactions == 0
            && self.divergences.is_empty()
            && self.minted == self.circulating() + self.burned + self.fees
    }
}

async fn total(client: &(impl GenericClient + Sync), sql: &str, world: i64) -> BackendResult<i64> {
    let row = client
        .query_one(sql, &[&world])
        .await
        .map_err(|e| map_pg_err("reconcile total", e))?;
    Ok(row.get::<_, Option<i64>>(0).unwrap_or(0))
}

async fn ledger_total(
    client: &(impl GenericClient + Sync),
    world: i64,
    kind: &str,
) -> BackendResult<i64> {
    let row = client
        .query_one(
            "SELECT COALESCE(SUM(e.delta_amount), 0)::bigint FROM tbg_origins.wallet_entries e
             JOIN tbg_origins.wallet_transactions t USING (tx_id)
             WHERE t.world_id = $1 AND e.account_kind = $2",
            &[&world, &kind],
        )
        .await
        .map_err(|e| map_pg_err("reconcile ledger total", e))?;
    Ok(row.get(0))
}

/// Rows of `(account_ref, expected materialized, actual ledger)` that disagree.
async fn mismatches(
    client: &(impl GenericClient + Sync),
    kind: &str,
    sql: &str,
    world: i64,
    report: &mut MonetaryReport,
) -> BackendResult<()> {
    for row in client
        .query(sql, &[&world])
        .await
        .map_err(|e| map_pg_err("reconcile mismatches", e))?
    {
        report.divergences.push(Divergence {
            kind: kind.to_owned(),
            account_ref: row.get(0),
            expected: row.get(1),
            actual: row.get(2),
        });
    }
    Ok(())
}

const WALLET_VS_LEDGER: &str = "
    WITH ledger AS (
        SELECT e.account_ref, SUM(e.delta_amount)::bigint AS total
        FROM tbg_origins.wallet_entries e JOIN tbg_origins.wallet_transactions t USING (tx_id)
        WHERE t.world_id = $1 AND e.account_kind = 'Character' GROUP BY e.account_ref)
    SELECT COALESCE('char:' || w.character_id, l.account_ref),
           COALESCE(w.available + w.reserved, 0), COALESCE(l.total, 0)
    FROM (SELECT * FROM tbg_origins.wallet_accounts WHERE world_id = $1) w
    FULL JOIN ledger l ON l.account_ref = 'char:' || w.character_id
    WHERE COALESCE(w.available + w.reserved, 0) <> COALESCE(l.total, 0)";

const BANK_VS_LEDGER: &str = "
    WITH ledger AS (
        SELECT e.account_ref, SUM(e.delta_amount)::bigint AS total
        FROM tbg_origins.wallet_entries e JOIN tbg_origins.wallet_transactions t USING (tx_id)
        WHERE t.world_id = $1 AND e.account_kind = 'CharacterBank' GROUP BY e.account_ref)
    SELECT COALESCE('bank:' || v.character_id, l.account_ref),
           COALESCE(v.stored_coins, 0), COALESCE(l.total, 0)
    FROM (SELECT * FROM tbg_origins.outpost_vaults WHERE world_id = $1) v
    FULL JOIN ledger l ON l.account_ref = 'bank:' || v.character_id
    WHERE COALESCE(v.stored_coins, 0) <> COALESCE(l.total, 0)";

const TREASURY_VS_LEDGER: &str = "
    WITH ledger AS (
        SELECT e.account_ref, SUM(e.delta_amount)::bigint AS total
        FROM tbg_origins.wallet_entries e JOIN tbg_origins.wallet_transactions t USING (tx_id)
        WHERE t.world_id = $1 AND e.account_kind = 'MerchantTreasury' GROUP BY e.account_ref)
    SELECT COALESCE('merchant:' || m.merchant_id, l.account_ref),
           COALESCE(m.treasury, 0), COALESCE(l.total, 0)
    FROM (SELECT * FROM tbg_origins.merchants WHERE world_id = $1) m
    FULL JOIN ledger l ON l.account_ref = 'merchant:' || m.merchant_id
    WHERE COALESCE(m.treasury, 0) <> COALESCE(l.total, 0)";

const RESERVED_VS_HOLDS: &str = "
    SELECT 'char:' || w.character_id, w.reserved, COALESCE(r.held, 0)::bigint
    FROM tbg_origins.wallet_accounts w
    LEFT JOIN (SELECT character_id, SUM(reserved_tokens) AS held
               FROM tbg_origins.resource_reservations
               WHERE world_id = $1 AND state = 'Active' GROUP BY character_id) r
           ON r.character_id = w.character_id
    WHERE w.world_id = $1 AND w.reserved <> COALESCE(r.held, 0)";

/// The supply of one world and every disagreement between balances and the ledger.
pub async fn reconcile(
    client: &(impl GenericClient + Sync),
    world: i64,
) -> BackendResult<MonetaryReport> {
    let mut report = MonetaryReport {
        world,
        minted: -ledger_total(client, world, "SystemMint").await?,
        burned: ledger_total(client, world, "SystemBurn").await?,
        fees: ledger_total(client, world, "SystemFeeSink").await?,
        escrow: ledger_total(client, world, "EscrowPool").await?,
        ..MonetaryReport::default()
    };
    report.migrated = total(
        client,
        "SELECT -SUM(e.delta_amount)::bigint FROM tbg_origins.wallet_entries e
         JOIN tbg_origins.wallet_transactions t USING (tx_id)
         WHERE t.world_id = $1 AND t.kind = 'preview_migration' AND e.account_kind = 'SystemMint'",
        world,
    )
    .await?;
    report.wallets_available = total(
        client,
        "SELECT SUM(available)::bigint FROM tbg_origins.wallet_accounts WHERE world_id = $1",
        world,
    )
    .await?;
    report.wallets_reserved = total(
        client,
        "SELECT SUM(reserved)::bigint FROM tbg_origins.wallet_accounts WHERE world_id = $1",
        world,
    )
    .await?;
    report.banks = total(
        client,
        "SELECT SUM(stored_coins)::bigint FROM tbg_origins.outpost_vaults WHERE world_id = $1",
        world,
    )
    .await?;
    report.treasuries = total(
        client,
        "SELECT SUM(treasury)::bigint FROM tbg_origins.merchants WHERE world_id = $1",
        world,
    )
    .await?;
    report.unbalanced_transactions = total(
        client,
        "SELECT COUNT(*)::bigint FROM (SELECT e.tx_id FROM tbg_origins.wallet_entries e
         JOIN tbg_origins.wallet_transactions t USING (tx_id) WHERE t.world_id = $1
         GROUP BY e.tx_id HAVING SUM(e.delta_amount) <> 0) unbalanced",
        world,
    )
    .await?;
    mismatches(
        client,
        "wallet_vs_ledger",
        WALLET_VS_LEDGER,
        world,
        &mut report,
    )
    .await?;
    mismatches(client, "bank_vs_ledger", BANK_VS_LEDGER, world, &mut report).await?;
    mismatches(
        client,
        "treasury_vs_ledger",
        TREASURY_VS_LEDGER,
        world,
        &mut report,
    )
    .await?;
    mismatches(
        client,
        "reserved_vs_holds",
        RESERVED_VS_HOLDS,
        world,
        &mut report,
    )
    .await?;
    Ok(report)
}

/// Keep every divergence for investigation.
pub async fn record_divergences(
    tx: &Transaction<'_>,
    report: &MonetaryReport,
) -> BackendResult<()> {
    for divergence in &report.divergences {
        tx.execute(
            "INSERT INTO tbg_origins.monetary_divergences (world_id, kind, account_ref, expected, actual)
             VALUES ($1, $2, $3, $4, $5)",
            &[
                &report.world,
                &divergence.kind,
                &divergence.account_ref,
                &divergence.expected,
                &divergence.actual,
            ],
        )
        .await
        .map_err(|e| map_pg_err("record divergence", e))?;
    }
    Ok(())
}

fn summary(report: &MonetaryReport) -> String {
    json!({
        "minted": report.minted, "migrated": report.migrated, "burned": report.burned,
        "fees": report.fees, "escrow": report.escrow, "available": report.wallets_available,
        "reserved": report.wallets_reserved, "banks": report.banks,
        "divergences": report.divergences.len(),
    })
    .to_string()
}

/// Coins the pre-ADR-0036 vault posted to `EscrowPool` (`outpost:<world>:<id>`) belong to the
/// owner's bank. Move each residual once into `CharacterBank`; the supply does not change.
async fn reclassify_vault_escrow(tx: &Transaction<'_>, world: i64) -> BackendResult<()> {
    let rows = tx
        .query(
            "SELECT e.account_ref, SUM(e.delta_amount)::bigint FROM tbg_origins.wallet_entries e
             JOIN tbg_origins.wallet_transactions t USING (tx_id)
             WHERE t.world_id = $1 AND e.account_kind = 'EscrowPool' AND e.account_ref LIKE 'outpost:%'
             GROUP BY e.account_ref HAVING SUM(e.delta_amount) <> 0",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("find vault escrow", e))?;
    for row in rows {
        let account: String = row.get(0);
        let residual: i64 = row.get(1);
        let owner = account
            .rsplit(':')
            .next()
            .and_then(|id| id.parse::<i64>().ok())
            .ok_or_else(|| {
                BackendError::EconomyInvariantViolation(format!("escrow ref {account}"))
            })?;
        let digest = sha256_bytes(format!("TBG-BANK-RECLASSIFY:{account}:{residual}").as_bytes());
        let mut raw = [0u8; 16];
        raw.copy_from_slice(&digest[..16]);
        let operation = Operation {
            id: Uuid128(raw),
            kind: "bank_reclassification",
            world,
        };
        if let Some(tx_id) = begin(tx, &operation).await? {
            post(
                tx,
                &tx_id,
                &[
                    ("EscrowPool", account.clone(), -residual),
                    ("CharacterBank", bank_ref(owner), residual),
                ],
            )
            .await?;
        }
    }
    Ok(())
}

/// Make the ledger the only authority, once, after a clean reconciliation. Idempotent: an
/// authority already on the ledger is only reconciled again. A dirty reconciliation records
/// its divergences and leaves the authority unchanged.
pub async fn finalize_cutover(tx: &Transaction<'_>, world: i64) -> BackendResult<MonetaryReport> {
    let before = reconcile(tx, world).await?;
    reclassify_vault_escrow(tx, world).await?;
    let after = reconcile(tx, world).await?;
    if !after.clean() {
        record_divergences(tx, &after).await?;
        return Err(BackendError::EconomyInvariantViolation(format!(
            "monetary reconciliation failed: {}",
            summary(&after)
        )));
    }
    if authority(tx).await? == Authority::Legacy {
        tx.execute(
            "UPDATE tbg_origins.monetary_authority
             SET state = 'ledger', cutover_at = clock_timestamp(),
                 before_report = $1::text::jsonb, after_report = $2::text::jsonb
             WHERE singleton",
            &[&summary(&before), &summary(&after)],
        )
        .await
        .map_err(|e| map_pg_err("record cutover", e))?;
    }
    Ok(after)
}
