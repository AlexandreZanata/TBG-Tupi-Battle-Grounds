//! Settle one deal inside the caller's savepoint. Lock order, shared by every commerce writer:
//! the character's progression and bag rows, the merchant's stock rows in item order, an
//! ECO07 supply order's cycle row, the character's wallet, the merchant treasury, then the
//! receipt.
use super::{deal::Deal, goods, orders, receipts, stock};
use crate::persistence::{StorageError, uuid_text};
use sha2::{Digest, Sha256};
use tbg_world_backend::{
    ids::Uuid128,
    pg_store::monetary::{self, Settlement, Shortfall},
};
use tbg_world_protocol::MarketResult;
use tokio_postgres::Transaction;

/// The ledger identity of a trade: the character's commerce revision, stable across retries.
fn operation_id(who: i64, revision: i64) -> Result<Uuid128, StorageError> {
    let mut hash = Sha256::new();
    hash.update(format!("TBG-MERCHANT-TRADE:{who}:{revision}"));
    let digest = hash.finalize();
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x50;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    Uuid128::parse_hyphenated(&uuid_text(u128::from_be_bytes(raw)))
        .map_err(|_| StorageError::Incompatible)
}

async fn settle_coins(
    tx: &Transaction<'_>,
    who: i64,
    merchant: &str,
    deal: &Deal<'_>,
    revision: i64,
) -> Result<Result<Option<String>, MarketResult>, StorageError> {
    if deal.coins == 0 {
        return Ok(Ok(None));
    }
    let operation = monetary::Operation {
        id: operation_id(who, revision)?,
        kind: "merchant_trade",
        world: 1,
    };
    let settled = monetary::settle_with_merchant(tx, operation, who, merchant, -deal.coins)
        .await
        .map_err(|_| StorageError::Conflict)?;
    Ok(match settled {
        Settlement::Applied { .. } => Ok(monetary::transaction_id(tx, &operation)
            .await
            .map_err(|_| StorageError::Conflict)?),
        Settlement::Short(Shortfall::Customer) => Err(MarketResult::InsufficientFunds),
        Settlement::Short(Shortfall::Merchant) => Err(MarketResult::MerchantNoFunds),
        // The revision is fresh under the character lock; a ledger replay means corruption.
        Settlement::Replayed => return Err(StorageError::Conflict),
    })
}

pub(super) async fn apply(
    tx: &Transaction<'_>,
    who: i64,
    merchant: &str,
    deal: &Deal<'_>,
    revision: i64,
) -> Result<MarketResult, StorageError> {
    let given: Vec<&str> = deal
        .goods
        .iter()
        .filter(|(_, d)| *d < 0)
        .map(|(id, _)| *id)
        .collect();
    let owned = goods::owned(tx, who, &given).await?;
    let missing = given.iter().zip(&owned).any(|(id, have)| {
        deal.goods
            .iter()
            .any(|(item, d)| item == id && i64::from(-*d) > *have)
    });
    if missing {
        return Ok(MarketResult::MissingItems);
    }
    if !goods::apply(tx, who, &deal.goods).await? {
        return Ok(MarketResult::InventoryFull);
    }
    if let Err(result) = stock::shift(tx, merchant, &deal.stocked).await? {
        return Ok(result);
    }
    let cycle = match deal.order {
        Some(order) => match orders::claim(tx, who, merchant, order, deal.quantity).await? {
            Ok(cycle) => Some(cycle),
            Err(result) => return Ok(result),
        },
        None => None,
    };
    let tx_id = match settle_coins(tx, who, merchant, deal, revision).await? {
        Ok(tx_id) => tx_id,
        Err(result) => return Ok(result),
    };
    receipts::insert(tx, who, revision, merchant, deal, tx_id.as_deref(), cycle).await?;
    Ok(MarketResult::Applied)
}
