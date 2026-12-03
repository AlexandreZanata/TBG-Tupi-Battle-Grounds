//! Updates the existing reward_token wallet through the backend's balanced SQL ledger.

use tbg_world_backend::{
    error::BackendError,
    ids::Uuid128,
    pg_store::wallet::{
        PgWalletEntry, PgWalletRow, lock_wallets_canonical, post_balanced_entries,
        update_wallet_balances,
    },
};
use tokio_postgres::Transaction;

use super::super::{StorageError, statement_failure};

pub(crate) async fn lock_wallet(
    tx: &Transaction<'_>,
    character: u64,
) -> Result<PgWalletRow, StorageError> {
    let id = i64::try_from(character).map_err(|_| StorageError::RejectedOperation)?;
    tx.execute(
        "INSERT INTO tbg_origins.wallet_accounts (world_id, character_id, currency_key)
         VALUES (1, $1, 'reward_token')
         ON CONFLICT (world_id, character_id, currency_key) DO NOTHING",
        &[&id],
    )
    .await
    .map_err(statement_failure)?;
    lock_wallets_canonical(tx, 1, &[character])
        .await
        .map_err(backend_failure)?
        .remove(&character)
        .ok_or(StorageError::Incompatible)
}

pub(crate) async fn post_wallet(
    tx: &Transaction<'_>,
    operation: Uuid128,
    kind: &str,
    wallet: PgWalletRow,
    delta: i64,
) -> Result<PgWalletRow, StorageError> {
    if delta == 0 {
        return Ok(wallet);
    }
    let available = wallet
        .available
        .checked_add(delta)
        .filter(|amount| *amount >= 0)
        .ok_or(StorageError::RejectedOperation)?;
    let economy_revision = wallet
        .economy_revision
        .checked_add(1)
        .filter(|revision| i64::try_from(*revision).is_ok())
        .ok_or(StorageError::RejectedOperation)?;
    let counterparty = match (kind, delta.is_positive()) {
        (_, true) => "SystemMint",
        ("clan_creation" | "exp_craft", false) => "SystemFeeSink",
        (_, false) => "SystemBurn",
    };
    let counter_delta = delta.checked_neg().ok_or(StorageError::RejectedOperation)?;
    post_balanced_entries(
        tx,
        operation,
        kind,
        &[
            PgWalletEntry {
                account_kind: "Character",
                account_ref: format!("char:{}", wallet.character_id),
                delta_amount: delta,
            },
            PgWalletEntry {
                account_kind: counterparty,
                account_ref: kind.to_owned(),
                delta_amount: counter_delta,
            },
        ],
    )
    .await
    .map_err(backend_failure)?;
    update_wallet_balances(tx, 1, wallet.character_id, available, wallet.reserved)
        .await
        .map_err(backend_failure)?;
    Ok(PgWalletRow {
        available,
        economy_revision,
        ..wallet
    })
}

pub(super) fn backend_failure(error: BackendError) -> StorageError {
    match error {
        BackendError::IdempotencyConflict(_) => StorageError::Conflict,
        BackendError::InvalidInput(_) | BackendError::EconomyInvariantViolation(_) => {
            StorageError::RejectedOperation
        }
        BackendError::NotFound(_) => StorageError::Incompatible,
        _ => StorageError::Unavailable,
    }
}
