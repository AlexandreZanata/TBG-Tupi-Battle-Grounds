//! The Tupi Coins monetary core (ADR-0036). Every change of a canonical balance passes here:
//! one balanced ledger transaction, the materialized positions it moves, and the operation
//! identity that makes a retry a no-op. No other module may change a balance with its own SQL.
//!
//! Canonical lock order inside one transaction: issuance budget, Explorer Bank row, wallets
//! in ascending character id, then merchant treasuries (ECO02).

mod bank;
mod budget;
mod postings;
mod reconcile;
mod reservations;
mod treasury;

pub use bank::{deposit, withdraw};
pub use budget::{close_budget, issue_from_budget, open_budget};
pub use postings::{Issuance, burn, fee, mint, transfer};
pub use reconcile::{Divergence, MonetaryReport, finalize_cutover, reconcile, record_divergences};
pub use reservations::{Recipient, capture, expire, release, reserve};
pub use treasury::{
    Funded, Funding, MERCHANT_FUNDING, Settlement, Shortfall, Treasury, fund_treasury,
    settle_with_merchant, transaction_id,
};

use tokio_postgres::{GenericClient, Transaction};

use crate::error::{BackendError, BackendResult};
use crate::ids::Uuid128;

use super::map_pg_err;

/// Which storage holds the money of record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Authority {
    /// Before the cutover: `character_balances` (historical catalogs only).
    Legacy,
    /// `wallet_accounts` and the ledger; there is no fallback to anything else.
    Ledger,
}

/// The recorded authority state; a database without the state table is `Legacy`.
pub async fn authority(client: &(impl GenericClient + Sync)) -> BackendResult<Authority> {
    let present: bool = client
        .query_one(
            "SELECT to_regclass('tbg_origins.monetary_authority') IS NOT NULL",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("monetary authority table", e))?
        .get(0);
    if !present {
        return Ok(Authority::Legacy);
    }
    let state: String = client
        .query_one(
            "SELECT state FROM tbg_origins.monetary_authority WHERE singleton",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("monetary authority state", e))?
        .get(0);
    Ok(if state == "ledger" {
        Authority::Ledger
    } else {
        Authority::Legacy
    })
}

/// A positive whole number of Tupi Coins, within PostgreSQL `bigint`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Coins(i64);

impl Coins {
    pub fn new(value: i64) -> BackendResult<Self> {
        if value > 0 {
            Ok(Self(value))
        } else {
            Err(BackendError::OutOfRange(format!(
                "coin amount {value} must be positive"
            )))
        }
    }

    pub fn get(self) -> i64 {
        self.0
    }
}

/// One character's money: spendable, held for an operation, and in the Explorer Bank.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Positions {
    pub available: i64,
    pub reserved: i64,
    pub bank: i64,
    pub revision: i64,
}

/// Applied once with its before and after positions, or recognized as a retry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Applied { before: Positions, after: Positions },
    Replayed,
}

/// The identity of one economic operation. A retry carries the same id and kind.
#[derive(Clone, Copy, Debug)]
pub struct Operation<'a> {
    pub id: Uuid128,
    pub kind: &'a str,
    pub world: i64,
}

pub(crate) fn character_ref(character: i64) -> String {
    format!("char:{character}")
}

pub(crate) fn bank_ref(character: i64) -> String {
    format!("bank:{character}")
}

/// Add or subtract without overflow and without going below zero.
fn shift(value: i64, delta: i64) -> BackendResult<i64> {
    value
        .checked_add(delta)
        .filter(|next| *next >= 0)
        .ok_or(BackendError::InsufficientFunds {
            available: value,
            required: delta.checked_neg().unwrap_or(i64::MAX),
        })
}

async fn lock_wallet(tx: &Transaction<'_>, world: i64, character: i64) -> BackendResult<Positions> {
    let row = tx
        .query_opt(
            "SELECT available, reserved, economy_revision FROM tbg_origins.wallet_accounts
             WHERE world_id = $1 AND character_id = $2 AND currency_key = 'reward_token'
             FOR UPDATE",
            &[&world, &character],
        )
        .await
        .map_err(|e| map_pg_err("lock wallet", e))?
        .ok_or_else(|| BackendError::NotFound(format!("wallet {world}/{character}")))?;
    Ok(Positions {
        available: row.get(0),
        reserved: row.get(1),
        bank: 0,
        revision: row.get(2),
    })
}

/// Lock two wallets in ascending character order, the canonical order for every transfer.
async fn lock_pair(
    tx: &Transaction<'_>,
    world: i64,
    first: i64,
    second: i64,
) -> BackendResult<(Positions, Positions)> {
    if first < second {
        let a = lock_wallet(tx, world, first).await?;
        Ok((a, lock_wallet(tx, world, second).await?))
    } else {
        let b = lock_wallet(tx, world, second).await?;
        Ok((lock_wallet(tx, world, first).await?, b))
    }
}

async fn store_wallet(
    tx: &Transaction<'_>,
    world: i64,
    character: i64,
    available: i64,
    reserved: i64,
) -> BackendResult<i64> {
    let row = tx
        .query_one(
            "UPDATE tbg_origins.wallet_accounts
             SET available = $3, reserved = $4, economy_revision = economy_revision + 1,
                 updated_at = clock_timestamp()
             WHERE world_id = $1 AND character_id = $2 AND currency_key = 'reward_token'
             RETURNING economy_revision",
            &[&world, &character, &available, &reserved],
        )
        .await
        .map_err(|e| map_pg_err("store wallet", e))?;
    Ok(row.get(0))
}

/// Whether this operation already committed. Checked before any lock or validation, so a
/// retry of an applied operation is recognized even when the balance has moved since.
async fn replayed(tx: &Transaction<'_>, operation: &Operation<'_>) -> BackendResult<bool> {
    Ok(tx
        .query_opt(
            "SELECT 1 FROM tbg_origins.wallet_transactions WHERE operation_id = $1::text::uuid AND kind = $2",
            &[&operation.id.to_hyphenated(), &operation.kind],
        )
        .await
        .map_err(|e| map_pg_err("check replay", e))?
        .is_some())
}

/// Open the ledger transaction of an operation, after every validation passed. `None` means
/// a concurrent attempt of the same operation committed first.
async fn begin(tx: &Transaction<'_>, operation: &Operation<'_>) -> BackendResult<Option<String>> {
    let row = tx
        .query_opt(
            "INSERT INTO tbg_origins.wallet_transactions (tx_id, operation_id, kind, world_id)
             VALUES (gen_random_uuid(), $1::text::uuid, $2, $3)
             ON CONFLICT (operation_id, kind) DO NOTHING
             RETURNING tx_id::text",
            &[
                &operation.id.to_hyphenated(),
                &operation.kind,
                &operation.world,
            ],
        )
        .await
        .map_err(|e| map_pg_err("begin monetary operation", e))?;
    Ok(row.map(|row| row.get(0)))
}

/// Write the balanced entries of one transaction; their sum is zero by construction.
async fn post(
    tx: &Transaction<'_>,
    tx_id: &str,
    entries: &[(&str, String, i64)],
) -> BackendResult<()> {
    let sum: i128 = entries.iter().map(|(_, _, delta)| i128::from(*delta)).sum();
    if entries.len() < 2 || sum != 0 || entries.iter().any(|(_, _, delta)| *delta == 0) {
        return Err(BackendError::EconomyInvariantViolation(format!(
            "unbalanced posting sum={sum}"
        )));
    }
    for (kind, account_ref, delta) in entries {
        tx.execute(
            "INSERT INTO tbg_origins.wallet_entries (tx_id, account_kind, account_ref, delta_amount)
             VALUES ($1::text::uuid, $2, $3, $4)",
            &[&tx_id, kind, account_ref, delta],
        )
        .await
        .map_err(|e| map_pg_err("post wallet entry", e))?;
    }
    Ok(())
}
