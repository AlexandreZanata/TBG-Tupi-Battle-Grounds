//! The recipient's private view of a merchant: catalog offers with shared stock (production
//! applied up to now), the player's own quantities, supply orders, wallet and free slots, and
//! the next operation revision.
use super::{Request, goods, orders, stock};
use crate::persistence::{StorageError, statement_failure};
use tbg_world_protocol::{
    BarterGood, MarketBarter, MarketOffer, MarketReceipt, MarketResult, MarketView,
};
use tokio_postgres::Transaction;

fn clamp16(value: i64) -> u16 {
    u16::try_from(value.max(0)).unwrap_or(u16::MAX)
}

fn price(value: Option<i64>) -> u32 {
    value.and_then(|v| u32::try_from(v).ok()).unwrap_or(0)
}

pub(super) async fn build(
    tx: &Transaction<'_>,
    req: &Request,
    capacity: i16,
    next: i64,
    result: MarketResult,
    receipt: Option<MarketReceipt>,
    (page, more, history): (u16, bool, Vec<MarketReceipt>),
) -> Result<MarketView, StorageError> {
    let who = req.character;
    let (shop, merchant) = req.shop()?;
    let items: Vec<&str> = merchant.trades.iter().map(|t| t.item_id.as_str()).collect();
    let owned = goods::owned(tx, who, &items).await?;
    let levels = stock::levels(tx, &shop.id).await?;
    let offers = merchant
        .trades
        .iter()
        .zip(owned)
        .map(|(trade, owned)| {
            let shelf = levels.iter().find(|s| s.item == trade.item_id);
            let maximum = shelf.map_or(0, |s| s.maximum);
            MarketOffer {
                item_id: trade.item_id.clone(),
                stock: clamp16(i64::from(shelf.map_or(0, |s| s.remaining.min(maximum)))),
                maximum: clamp16(i64::from(maximum)),
                buy_price: price(trade.merchant_buy_price),
                sell_price: price(trade.merchant_sell_price),
                owned: clamp16(owned),
                per_hour: shelf.map_or(0, |s| i16::try_from(s.per_hour).unwrap_or(0)),
                capacity: shelf.map_or(0, |s| {
                    if s.per_hour > 0 {
                        clamp16(i64::from(s.capacity.min(maximum)))
                    } else {
                        0
                    }
                }),
            }
        })
        .collect();
    let requested: Vec<&str> = merchant
        .orders
        .iter()
        .map(|o| o.request.item_id.as_str())
        .collect();
    let requested = goods::owned(tx, who, &requested).await?;
    let orders = orders::view(tx, who, &shop.id, &merchant.orders, &requested).await?;
    let goods = |parts: &[tbg_world_backend::content::ItemQty]| {
        parts
            .iter()
            .map(|p| BarterGood {
                item_id: p.item_id.clone(),
                quantity: u8::try_from(p.qty).unwrap_or(u8::MAX),
            })
            .collect()
    };
    let barters = merchant
        .barters
        .iter()
        .map(|b| MarketBarter {
            inputs: goods(&b.inputs),
            outputs: goods(&b.outputs),
        })
        .collect();
    let row = tx
        .query_one(
            "SELECT (SELECT available FROM tbg_origins.wallet_accounts
                     WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'),
                    (SELECT economy_revision FROM tbg_origins.wallet_accounts
                     WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'),
                    (SELECT treasury FROM tbg_origins.merchants
                     WHERE world_id = 1 AND merchant_id = $2),
                    (SELECT count(*) FROM tbg_origins.inventory_slots
                     WHERE world_id = 1 AND character_id = $1)",
            &[&who, &shop.id],
        )
        .await
        .map_err(statement_failure)?;
    let wallet: Option<i64> = row.get(0);
    let wallet_revision: Option<i64> = row.get(1);
    let treasury: Option<i64> = row.get(2);
    let (Some(wallet), Some(wallet_revision), Some(treasury)) = (wallet, wallet_revision, treasury)
    else {
        return Err(StorageError::Incompatible);
    };
    let used: i64 = row.get(3);
    Ok(MarketView {
        epoch: req.epoch,
        merchant: shop.id.clone(),
        prices: shop.price_revision,
        revision: next as u64,
        wallet: wallet as u64,
        wallet_revision: wallet_revision as u64,
        treasury: treasury as u64,
        free_slots: clamp16(i64::from(capacity) - used),
        offers,
        barters,
        orders,
        result,
        receipt,
        page,
        more,
        history,
    })
}
