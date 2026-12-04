//! The Explorer Bank: coins kept in the owner's own bank account. Deposits and withdrawals are
//! internal transfers between the owner's wallet and bank; the money supply never changes.

use tokio_postgres::Transaction;

use super::{
    Coins, Operation, Outcome, Positions, bank_ref, begin, character_ref, lock_wallet, post,
    replayed, shift, store_wallet,
};
use crate::error::{BackendError, BackendResult};
use crate::pg_store::map_pg_err;

/// The bank row is the vault row; it is locked before the wallet (canonical order).
async fn lock_bank(tx: &Transaction<'_>, world: i64, character: i64) -> BackendResult<i64> {
    tx.query_opt(
        "SELECT stored_coins FROM tbg_origins.outpost_vaults
         WHERE world_id = $1 AND character_id = $2 FOR UPDATE",
        &[&world, &character],
    )
    .await
    .map_err(|e| map_pg_err("lock bank", e))?
    .map(|row| row.get(0))
    .ok_or_else(|| BackendError::NotFound(format!("bank {world}/{character}")))
}

async fn move_to_bank(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    character: i64,
    delta: i64,
) -> BackendResult<Outcome> {
    if replayed(tx, &operation).await? {
        return Ok(Outcome::Replayed);
    }
    let stored = lock_bank(tx, operation.world, character).await?;
    let wallet = lock_wallet(tx, operation.world, character).await?;
    let before = Positions {
        bank: stored,
        ..wallet
    };
    let available = shift(wallet.available, -delta)?;
    let bank = shift(stored, delta)?;
    let Some(tx_id) = begin(tx, &operation).await? else {
        return Ok(Outcome::Replayed);
    };
    post(
        tx,
        &tx_id,
        &[
            ("Character", character_ref(character), -delta),
            ("CharacterBank", bank_ref(character), delta),
        ],
    )
    .await?;
    tx.execute(
        "UPDATE tbg_origins.outpost_vaults SET stored_coins = $3
         WHERE world_id = $1 AND character_id = $2",
        &[&operation.world, &character, &bank],
    )
    .await
    .map_err(|e| map_pg_err("store bank", e))?;
    let revision = store_wallet(tx, operation.world, character, available, wallet.reserved).await?;
    Ok(Outcome::Applied {
        before,
        after: Positions {
            available,
            bank,
            revision,
            ..before
        },
    })
}

/// Wallet → bank. Refused when the wallet cannot cover it.
pub async fn deposit(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    character: i64,
    amount: Coins,
) -> BackendResult<Outcome> {
    move_to_bank(tx, operation, character, amount.get()).await
}

/// Bank → wallet. Refused when the bank cannot cover it; a bank never goes negative.
pub async fn withdraw(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    character: i64,
    amount: Coins,
) -> BackendResult<Outcome> {
    move_to_bank(tx, operation, character, -amount.get()).await
}
