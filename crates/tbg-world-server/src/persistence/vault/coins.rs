//! The Explorer Bank's coin page (ADR-0036): Tupi Coins move between the owner's wallet and
//! bank through the monetary core, so every move is one balanced ledger transaction.
use super::{StorageError, statement_failure};
use tbg_world_backend::{
    error::BackendError,
    ids::{Uuid128, sha256_bytes},
    pg_store::monetary,
};
use tokio_postgres::Transaction;

/// The owner's wallet, locked after the vault row (canonical order). Every character has its
/// wallet since creation or the cutover; none is created here.
pub(super) async fn lock(tx: &Transaction<'_>, who: i64) -> Result<(i64, i64), StorageError> {
    let row = tx
        .query_opt(
            "SELECT available, economy_revision FROM tbg_origins.wallet_accounts
             WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token' FOR UPDATE",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .ok_or(StorageError::Incompatible)?;
    Ok((row.get(0), row.get(1)))
}

/// Deposit (positive) or withdraw (negative); `false` when the source cannot cover it.
pub(super) async fn transfer(
    tx: &Transaction<'_>,
    who: i64,
    revision: u64,
    delta: i64,
) -> Result<bool, StorageError> {
    let amount = delta
        .checked_abs()
        .and_then(|value| monetary::Coins::new(value).ok())
        .ok_or(StorageError::RejectedOperation)?;
    // The vault revision makes the operation unique; a replay never moves coins twice.
    let digest = sha256_bytes(format!("TBG-EXPLORER-BANK:{who}:{revision}:{delta}").as_bytes());
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    let operation = monetary::Operation {
        id: Uuid128(raw),
        kind: "explorer_bank",
        world: 1,
    };
    let outcome = if delta > 0 {
        monetary::deposit(tx, operation, who, amount).await
    } else {
        monetary::withdraw(tx, operation, who, amount).await
    };
    match outcome {
        Ok(monetary::Outcome::Applied { .. }) => Ok(true),
        Err(BackendError::InsufficientFunds { .. }) => Ok(false),
        Ok(monetary::Outcome::Replayed) | Err(_) => Err(StorageError::Conflict),
    }
}
