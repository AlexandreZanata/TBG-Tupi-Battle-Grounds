//! Mint, burn, fee and transfer: the operations that move coins between owners and the
//! system accounts.

use tokio_postgres::Transaction;

use super::{
    Coins, Operation, Outcome, Positions, begin, character_ref, lock_pair, lock_wallet, post,
    replayed, shift, store_wallet,
};
use crate::error::{BackendError, BackendResult};
use crate::monetary::MonetaryPolicy;
use crate::pg_store::map_pg_err;

/// Why new coins exist: the authorized source, the event and the content that promised them.
#[derive(Clone, Copy, Debug)]
pub struct Issuance<'a> {
    pub source: &'a str,
    pub beneficiary: i64,
    pub amount: Coins,
    /// The authoritative event, e.g. `defeat:<run>:<ordinal>`; one payout per beneficiary.
    pub event_key: &'a str,
    pub content_revision: i64,
    pub reason: &'a str,
    pub budget: Option<&'a str>,
}

/// Create coins for a beneficiary. Only a server-side source the policy enables may mint.
pub async fn mint(
    tx: &Transaction<'_>,
    policy: &MonetaryPolicy,
    operation: Operation<'_>,
    issuance: &Issuance<'_>,
) -> BackendResult<Outcome> {
    let amount = issuance.amount.get();
    policy.authorize(issuance.source, amount, issuance.budget.is_some())?;
    if replayed(tx, &operation).await? {
        return Ok(Outcome::Replayed);
    }
    let before = lock_wallet(tx, operation.world, issuance.beneficiary).await?;
    let available = shift(before.available, amount)?;
    let Some(tx_id) = begin(tx, &operation).await? else {
        return Ok(Outcome::Replayed);
    };
    post(
        tx,
        &tx_id,
        &[
            (
                "SystemMint",
                format!("issuance:{}", issuance.source),
                -amount,
            ),
            ("Character", character_ref(issuance.beneficiary), amount),
        ],
    )
    .await?;
    tx.execute(
        "INSERT INTO tbg_origins.monetary_issuance (tx_id, world_id, source,
            beneficiary_character_id, beneficiary_account, amount, event_key, content_revision,
            reason, budget_key)
         VALUES ($1::text::uuid, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        &[
            &tx_id,
            &operation.world,
            &issuance.source,
            &issuance.beneficiary,
            &character_ref(issuance.beneficiary),
            &amount,
            &issuance.event_key,
            &issuance.content_revision,
            &issuance.reason,
            &issuance.budget,
        ],
    )
    .await
    .map_err(|e| map_pg_err("record issuance", e))?;
    let revision = store_wallet(
        tx,
        operation.world,
        issuance.beneficiary,
        available,
        before.reserved,
    )
    .await?;
    Ok(Outcome::Applied {
        before,
        after: Positions {
            available,
            revision,
            ..before
        },
    })
}

/// Move spendable coins from one owner to a system account (burn or fee sink).
async fn retire(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    payer: i64,
    amount: Coins,
    account: (&str, String),
) -> BackendResult<Outcome> {
    if replayed(tx, &operation).await? {
        return Ok(Outcome::Replayed);
    }
    let before = lock_wallet(tx, operation.world, payer).await?;
    let available = shift(before.available, -amount.get())?;
    let Some(tx_id) = begin(tx, &operation).await? else {
        return Ok(Outcome::Replayed);
    };
    post(
        tx,
        &tx_id,
        &[
            ("Character", character_ref(payer), -amount.get()),
            (account.0, account.1, amount.get()),
        ],
    )
    .await?;
    let revision = store_wallet(tx, operation.world, payer, available, before.reserved).await?;
    Ok(Outcome::Applied {
        before,
        after: Positions {
            available,
            revision,
            ..before
        },
    })
}

/// Destroy coins for good: they leave circulation and are counted as burned.
pub async fn burn(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    payer: i64,
    amount: Coins,
    reason: &str,
) -> BackendResult<Outcome> {
    retire(
        tx,
        operation,
        payer,
        amount,
        ("SystemBurn", format!("burn:{reason}")),
    )
    .await
}

/// A system fee: retired from circulation, counted apart from burns. A fee paid to another
/// owner is a `transfer`, never a fee.
pub async fn fee(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    payer: i64,
    amount: Coins,
    purpose: &str,
) -> BackendResult<Outcome> {
    retire(
        tx,
        operation,
        payer,
        amount,
        ("SystemFeeSink", format!("fee:{purpose}")),
    )
    .await
}

/// Move spendable coins between two characters of the same world.
pub async fn transfer(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    from: i64,
    to: i64,
    amount: Coins,
) -> BackendResult<Outcome> {
    if from == to {
        return Err(BackendError::SelfActionForbidden("transfer to self".into()));
    }
    if replayed(tx, &operation).await? {
        return Ok(Outcome::Replayed);
    }
    let (payer, payee) = lock_pair(tx, operation.world, from, to).await?;
    let paid = shift(payer.available, -amount.get())?;
    let received = shift(payee.available, amount.get())?;
    let Some(tx_id) = begin(tx, &operation).await? else {
        return Ok(Outcome::Replayed);
    };
    post(
        tx,
        &tx_id,
        &[
            ("Character", character_ref(from), -amount.get()),
            ("Character", character_ref(to), amount.get()),
        ],
    )
    .await?;
    let revision = store_wallet(tx, operation.world, from, paid, payer.reserved).await?;
    store_wallet(tx, operation.world, to, received, payee.reserved).await?;
    Ok(Outcome::Applied {
        before: payer,
        after: Positions {
            available: paid,
            revision,
            ..payer
        },
    })
}
