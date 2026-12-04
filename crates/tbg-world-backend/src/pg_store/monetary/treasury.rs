//! Merchant treasuries (ECO02): the `MerchantTreasury` ledger account `merchant:<id>`,
//! materialized in `tbg_origins.merchants.treasury`. Only an explicit, policy-authorized
//! issuance adds new coins; every trade moves coins between one customer and one merchant.

use tokio_postgres::Transaction;

use super::{Coins, Operation, Positions, begin, character_ref, lock_wallet, post, replayed};
use super::{shift, store_wallet};
use crate::error::{BackendError, BackendResult};
use crate::monetary::MonetaryPolicy;
use crate::pg_store::map_pg_err;

/// The policy source that may create coins for a merchant treasury.
pub const MERCHANT_FUNDING: &str = "merchant_funding";

pub(crate) fn merchant_ref(merchant: &str) -> String {
    format!("merchant:{merchant}")
}

/// A treasury balance and its revision.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Treasury {
    pub balance: i64,
    pub revision: i64,
}

async fn lock_treasury(
    tx: &Transaction<'_>,
    world: i64,
    merchant: &str,
) -> BackendResult<Treasury> {
    let row = tx
        .query_opt(
            "SELECT treasury, treasury_revision FROM tbg_origins.merchants
             WHERE world_id = $1 AND merchant_id = $2 FOR UPDATE",
            &[&world, &merchant],
        )
        .await
        .map_err(|e| map_pg_err("lock merchant treasury", e))?
        .ok_or_else(|| BackendError::NotFound(format!("merchant {world}/{merchant}")))?;
    Ok(Treasury {
        balance: row.get(0),
        revision: row.get(1),
    })
}

async fn store_treasury(
    tx: &Transaction<'_>,
    world: i64,
    merchant: &str,
    balance: i64,
) -> BackendResult<Treasury> {
    let row = tx
        .query_one(
            "UPDATE tbg_origins.merchants
             SET treasury = $3, treasury_revision = treasury_revision + 1
             WHERE world_id = $1 AND merchant_id = $2 RETURNING treasury_revision",
            &[&world, &merchant, &balance],
        )
        .await
        .map_err(|e| map_pg_err("store merchant treasury", e))?;
    Ok(Treasury {
        balance,
        revision: row.get(0),
    })
}

/// Why a merchant receives new coins: an authorized, recorded and bounded funding event.
#[derive(Clone, Copy, Debug)]
pub struct Funding<'a> {
    pub merchant: &'a str,
    pub amount: Coins,
    /// One funding per merchant and key, e.g. `seed:<merchant>` or an operator ticket.
    pub event_key: &'a str,
    pub content_revision: i64,
    pub reason: &'a str,
}

/// A funding applied once, or recognized as a retry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Funded {
    Applied { before: Treasury, after: Treasury },
    Replayed,
}

/// Create coins for a merchant treasury. Never automatic: a caller names the event.
pub async fn fund_treasury(
    tx: &Transaction<'_>,
    policy: &MonetaryPolicy,
    operation: Operation<'_>,
    funding: &Funding<'_>,
) -> BackendResult<Funded> {
    let amount = funding.amount.get();
    policy.authorize(MERCHANT_FUNDING, amount, false)?;
    if replayed(tx, &operation).await? {
        return Ok(Funded::Replayed);
    }
    let before = lock_treasury(tx, operation.world, funding.merchant).await?;
    let balance = shift(before.balance, amount)?;
    let Some(tx_id) = begin(tx, &operation).await? else {
        return Ok(Funded::Replayed);
    };
    let account = merchant_ref(funding.merchant);
    post(
        tx,
        &tx_id,
        &[
            (
                "SystemMint",
                format!("issuance:{MERCHANT_FUNDING}"),
                -amount,
            ),
            ("MerchantTreasury", account.clone(), amount),
        ],
    )
    .await?;
    tx.execute(
        "INSERT INTO tbg_origins.monetary_issuance (tx_id, world_id, source,
            beneficiary_character_id, beneficiary_account, amount, event_key, content_revision,
            reason, budget_key)
         VALUES ($1::text::uuid, $2, $3, NULL, $4, $5, $6, $7, $8, NULL)",
        &[
            &tx_id,
            &operation.world,
            &MERCHANT_FUNDING,
            &account,
            &amount,
            &funding.event_key,
            &funding.content_revision,
            &funding.reason,
        ],
    )
    .await
    .map_err(|e| map_pg_err("record merchant funding", e))?;
    let after = store_treasury(tx, operation.world, funding.merchant, balance).await?;
    Ok(Funded::Applied { before, after })
}

/// Which side of a trade could not pay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shortfall {
    Customer,
    Merchant,
}

/// One settlement between a customer's wallet and a merchant treasury.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Settlement {
    Applied {
        wallet: Positions,
        treasury: Treasury,
    },
    Replayed,
    Short(Shortfall),
}

/// Move coins between a customer and a merchant: positive `to_merchant` is a purchase, negative
/// a sale. Locks the wallet, then the treasury (wallets before treasuries, canonical order).
pub async fn settle_with_merchant(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    customer: i64,
    merchant: &str,
    to_merchant: i64,
) -> BackendResult<Settlement> {
    if to_merchant == 0 {
        return Err(BackendError::OutOfRange("a settlement moves coins".into()));
    }
    if replayed(tx, &operation).await? {
        return Ok(Settlement::Replayed);
    }
    let wallet = lock_wallet(tx, operation.world, customer).await?;
    let treasury = lock_treasury(tx, operation.world, merchant).await?;
    let Some(available) = wallet
        .available
        .checked_sub(to_merchant)
        .filter(|v| *v >= 0)
    else {
        return Ok(Settlement::Short(Shortfall::Customer));
    };
    let Some(balance) = treasury
        .balance
        .checked_add(to_merchant)
        .filter(|v| *v >= 0)
    else {
        return Ok(Settlement::Short(Shortfall::Merchant));
    };
    let Some(tx_id) = begin(tx, &operation).await? else {
        return Ok(Settlement::Replayed);
    };
    post(
        tx,
        &tx_id,
        &[
            ("Character", character_ref(customer), -to_merchant),
            ("MerchantTreasury", merchant_ref(merchant), to_merchant),
        ],
    )
    .await?;
    let revision = store_wallet(tx, operation.world, customer, available, wallet.reserved).await?;
    let treasury = store_treasury(tx, operation.world, merchant, balance).await?;
    Ok(Settlement::Applied {
        wallet: Positions {
            available,
            revision,
            ..wallet
        },
        treasury,
    })
}

/// The ledger transaction id of a committed operation, to link a commercial receipt.
pub async fn transaction_id(
    tx: &Transaction<'_>,
    operation: &Operation<'_>,
) -> BackendResult<Option<String>> {
    Ok(tx
        .query_opt(
            "SELECT tx_id::text FROM tbg_origins.wallet_transactions
             WHERE operation_id = $1::text::uuid AND kind = $2",
            &[&operation.id.to_hyphenated(), &operation.kind],
        )
        .await
        .map_err(|e| map_pg_err("find monetary transaction", e))?
        .map(|row| row.get(0)))
}
