//! Turn a request into the authority's terms: catalog price, quantities and the player's side
//! of every good and coin. A quote that no longer matches the catalog is refused, never adjusted.
use super::Request;
use tbg_world_backend::content::{ItemQty, MerchantDef, NpcShopDef, OrderDef};
use tbg_world_protocol::{MarketAction, MarketResult};

pub(super) struct Deal<'a> {
    pub kind: &'static str,
    pub offer_id: &'a str,
    pub offer_index: u8,
    /// Units for a buy or sell; repetitions for a barter.
    pub quantity: i32,
    pub unit_price: i64,
    pub price_revision: i32,
    /// The good shown in the history.
    pub item: &'a str,
    /// The player's side: received (+) or given (-).
    pub goods: Vec<(&'a str, i32)>,
    /// The player's coins: received (+) or paid (-).
    pub coins: i64,
    /// The goods that move the merchant's shelf: every good, except an order's request,
    /// which the establishment consumes (ECO07).
    pub stocked: Vec<(&'a str, i32)>,
    /// The supply order a delivery fills (ECO07).
    pub order: Option<&'a OrderDef>,
}

fn side<'a>(parts: &'a [ItemQty], sign: i32, times: i32) -> impl Iterator<Item = (&'a str, i32)> {
    parts
        .iter()
        .map(move |p| (p.item_id.as_str(), sign * times * p.qty as i32))
}

pub(super) fn resolve<'a>(
    req: &Request,
    shop: &'a NpcShopDef,
    merchant: &'a MerchantDef,
) -> Result<Deal<'a>, MarketResult> {
    // Only the price list the player was quoted is honoured.
    if req.prices != shop.price_revision {
        return Err(MarketResult::OfferChanged);
    }
    let price_revision =
        i32::try_from(shop.price_revision).map_err(|_| MarketResult::Unavailable)?;
    match req.action {
        MarketAction::Buy {
            offer,
            quantity,
            unit_price,
        } => {
            if !req.counter.buy {
                return Err(MarketResult::Unavailable);
            }
            let trade = merchant
                .trades
                .get(usize::from(offer))
                .ok_or(MarketResult::OfferChanged)?;
            let price = trade
                .merchant_sell_price
                .filter(|p| *p == i64::from(unit_price))
                .ok_or(MarketResult::OfferChanged)?;
            let quantity = i32::from(quantity);
            Ok(Deal {
                kind: "buy",
                offer_id: &trade.id,
                offer_index: offer,
                quantity,
                unit_price: price,
                price_revision,
                item: &trade.item_id,
                goods: vec![(&trade.item_id, quantity)],
                coins: price
                    .checked_mul(-i64::from(quantity))
                    .ok_or(MarketResult::Unavailable)?,
                stocked: vec![(&trade.item_id, quantity)],
                order: None,
            })
        }
        MarketAction::Sell {
            offer,
            quantity,
            unit_price,
        } => {
            if !req.counter.sell {
                return Err(MarketResult::Unavailable);
            }
            let trade = merchant
                .trades
                .get(usize::from(offer))
                .ok_or(MarketResult::OfferChanged)?;
            let price = trade
                .merchant_buy_price
                .filter(|p| *p == i64::from(unit_price))
                .ok_or(MarketResult::OfferChanged)?;
            let quantity = i32::from(quantity);
            Ok(Deal {
                kind: "sell",
                offer_id: &trade.id,
                offer_index: offer,
                quantity,
                unit_price: price,
                price_revision,
                item: &trade.item_id,
                goods: vec![(&trade.item_id, -quantity)],
                coins: price
                    .checked_mul(i64::from(quantity))
                    .ok_or(MarketResult::Unavailable)?,
                stocked: vec![(&trade.item_id, -quantity)],
                order: None,
            })
        }
        MarketAction::Barter { offer, times } => {
            if !req.counter.barter {
                return Err(MarketResult::Unavailable);
            }
            let barter = merchant
                .barters
                .get(usize::from(offer))
                .ok_or(MarketResult::OfferChanged)?;
            let times = i32::from(times);
            let goods: Vec<_> = side(&barter.inputs, -1, times)
                .chain(side(&barter.outputs, 1, times))
                .collect();
            Ok(Deal {
                kind: "barter",
                offer_id: &barter.id,
                offer_index: offer,
                quantity: times,
                unit_price: 0,
                price_revision,
                item: barter.outputs.first().map_or("", |o| o.item_id.as_str()),
                stocked: goods.clone(),
                goods,
                coins: 0,
                order: None,
            })
        }
        MarketAction::Deliver { order, lots } => {
            deliver(req, merchant, price_revision, order, lots)
        }
        MarketAction::Inspect | MarketAction::History { .. } => Err(MarketResult::Ready),
    }
}

/// ECO07: a delivery gives the request and receives the reward per lot, both from the catalog.
fn deliver<'a>(
    req: &Request,
    merchant: &'a MerchantDef,
    price_revision: i32,
    index: u8,
    lots: u16,
) -> Result<Deal<'a>, MarketResult> {
    if !req.counter.orders {
        return Err(MarketResult::Unavailable);
    }
    let order = merchant
        .orders
        .get(usize::from(index))
        .ok_or(MarketResult::OfferChanged)?;
    let lots = i32::from(lots);
    let request = (
        order.request.item_id.as_str(),
        -lots * order.request.qty as i32,
    );
    let rewards: Vec<_> = side(&order.reward_items, 1, lots).collect();
    Ok(Deal {
        kind: "order",
        offer_id: &order.id,
        offer_index: index,
        quantity: lots,
        unit_price: order.reward_coins,
        price_revision,
        item: &order.request.item_id,
        goods: std::iter::once(request).chain(rewards.clone()).collect(),
        coins: order
            .reward_coins
            .checked_mul(i64::from(lots))
            .ok_or(MarketResult::Unavailable)?,
        stocked: rewards,
        order: Some(order),
    })
}
