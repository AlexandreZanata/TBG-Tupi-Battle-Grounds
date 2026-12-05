//! ECO02 Universal NPC Commerce at a counter: one PostgreSQL transaction per request, the
//! character's commerce revision as the operation identity, and a savepoint around every trade
//! so a refusal changes nothing. The authority supplies the merchant and its reach. ECO07 adds
//! elapsed-time production on the stock rows and supply orders on the same settlement.
mod admin;
mod deal;
mod orders;
mod production;
mod receipts;
pub(crate) mod seed;
mod stock;
mod trade;
mod view;

use super::{
    StorageError, commit_failure, ground::goods, ground::rules::Hunting, statement_failure,
};
use std::sync::Arc;
use tbg_world_backend::content::{MerchantDef, NpcShopDef};
use tbg_world_protocol::{MarketAction, MarketResult, MarketView};
use tokio_postgres::{Client, Transaction};

/// The commerce capabilities the authority found available at the counter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Counter {
    pub buy: bool,
    pub sell: bool,
    pub barter: bool,
    /// ECO07 supply orders.
    pub orders: bool,
}

pub(crate) struct Request {
    pub character: i64,
    pub epoch: u64,
    pub hunting: Arc<Hunting>,
    pub merchant: String,
    pub counter: Counter,
    pub revision: u64,
    pub prices: u32,
    pub action: MarketAction,
}

impl Request {
    fn shop(&self) -> Result<(&NpcShopDef, &MerchantDef), StorageError> {
        let shop = self
            .hunting
            .catalog
            .shops
            .get(&self.merchant)
            .ok_or(StorageError::Incompatible)?;
        Ok((
            shop,
            shop.merchant.as_ref().ok_or(StorageError::Incompatible)?,
        ))
    }
}

/// The stable key of a refusal in the aggregate rejection counters.
fn refusal(result: MarketResult) -> Option<&'static str> {
    Some(match result {
        MarketResult::Ready | MarketResult::Applied => return None,
        MarketResult::Stale => "stale",
        MarketResult::OfferChanged => "offer_changed",
        MarketResult::InsufficientFunds => "insufficient_funds",
        MarketResult::InsufficientStock => "insufficient_stock",
        MarketResult::InventoryFull => "inventory_full",
        MarketResult::MerchantNoFunds => "merchant_no_funds",
        MarketResult::MerchantStockFull => "merchant_stock_full",
        MarketResult::MissingItems => "missing_items",
        MarketResult::Conflict => "conflict",
        MarketResult::Unavailable => "unavailable",
        MarketResult::OrderFilled => "order_filled",
        MarketResult::OrderLimit => "order_limit",
    })
}

async fn count_refusal(
    tx: &Transaction<'_>,
    merchant: &str,
    reason: &str,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.merchant_rejections (world_id, merchant_id, day, reason, count)
         VALUES (1, $1, current_date, $2, 1)
         ON CONFLICT (world_id, merchant_id, day, reason)
         DO UPDATE SET count = merchant_rejections.count + 1",
        &[&merchant, &reason],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

/// Settle one trade at the next revision inside a savepoint; anything but `Applied` rolls back.
async fn attempt(
    tx: &mut Transaction<'_>,
    req: &Request,
    revision: i64,
) -> Result<MarketResult, StorageError> {
    let (shop, merchant) = req.shop()?;
    let deal = match deal::resolve(req, shop, merchant) {
        Ok(deal) => deal,
        Err(result) => return Ok(result),
    };
    let savepoint = tx
        .savepoint("merchant_trade")
        .await
        .map_err(statement_failure)?;
    let result = trade::apply(&savepoint, req.character, &shop.id, &deal, revision).await?;
    if result == MarketResult::Applied {
        savepoint.commit().await.map_err(statement_failure)?;
    } else {
        savepoint.rollback().await.map_err(statement_failure)?;
    }
    Ok(result)
}

pub(crate) async fn perform(client: &mut Client, req: Request) -> Result<MarketView, StorageError> {
    let who = req.character;
    let mut tx = client.transaction().await.map_err(statement_failure)?;
    // The progression row serializes every bag and commerce change of this character.
    let capacity = goods::lock(&tx, who).await?;
    let next = receipts::next_revision(&tx, who).await?;
    let mut page = (0, false, Vec::new());
    let mut receipt = None;
    let result = match req.action {
        MarketAction::Inspect => MarketResult::Ready,
        MarketAction::History { page: index } => {
            page = receipts::page(&tx, who, index).await?;
            MarketResult::Ready
        }
        _ => {
            let expected =
                i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)?;
            let result = if expected < next {
                // A retry of a committed request returns its receipt; other terms conflict.
                let (result, original) = receipts::replay(&tx, who, expected, &req).await?;
                receipt = original;
                result
            } else if expected > next {
                MarketResult::Stale
            } else {
                attempt(&mut tx, &req, expected).await?
            };
            if result == MarketResult::Applied && receipt.is_none() {
                receipt = receipts::find(&tx, who, expected).await?;
            }
            if let Some(reason) = refusal(result) {
                count_refusal(&tx, &req.merchant, reason).await?;
            }
            result
        }
    };
    let next = receipts::next_revision(&tx, who).await?;
    let view = view::build(&tx, &req, capacity, next, result, receipt, page).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(view)
}
