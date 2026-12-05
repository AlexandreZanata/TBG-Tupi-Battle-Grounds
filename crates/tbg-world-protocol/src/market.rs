//! ECO02 wire 1.15: a recipient-only merchant view (offers, stock, prices, barters, the next
//! operation revision and private receipts) and the bounded trade requests that name it.
//! ECO07 wire 1.23 adds each offer's production rate and the establishment's supply orders.
use crate::{
    WireError,
    codec::{Reader, Writer},
};
use serde::{Deserialize, Serialize};

pub const MAX_MARKET_OFFERS: usize = 32;
pub const MAX_MARKET_BARTERS: usize = 12;
pub const MAX_BARTER_GOODS: usize = 3;
pub const MAX_MARKET_HISTORY: usize = 8;
pub const MAX_TRADE_QUANTITY: u16 = 999;
pub const MAX_BARTER_TIMES: u16 = 99;
pub const MAX_MARKET_ORDERS: usize = 6;
pub const MAX_ORDER_REWARDS: usize = 2;
/// Lots one delivery may settle; the catalog caps a cycle at 500.
pub const MAX_ORDER_LOTS: u16 = 99;
const MAX_STOCK: u16 = 9_999;
const MAX_PRODUCTION: i16 = 10_000;

/// A request at the merchant counter the player stands at. The server resolves the merchant.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum MarketAction {
    Inspect,
    /// Take `quantity` units of offer `offer`, paying the quoted `unit_price` each.
    Buy {
        offer: u8,
        quantity: u16,
        unit_price: u32,
    },
    /// Give `quantity` units of offer `offer`, receiving the quoted `unit_price` each.
    Sell {
        offer: u8,
        quantity: u16,
        unit_price: u32,
    },
    /// Settle barter `offer` this many times.
    Barter {
        offer: u8,
        times: u16,
    },
    /// One page of the player's own receipts, newest first.
    History {
        page: u16,
    },
    /// Deliver `lots` lots to supply order `order` (ECO07).
    Deliver {
        order: u8,
        lots: u16,
    },
}

impl MarketAction {
    pub fn trades(self) -> bool {
        matches!(
            self,
            Self::Buy { .. } | Self::Sell { .. } | Self::Barter { .. } | Self::Deliver { .. }
        )
    }

    pub(crate) fn validate(self, revision: u64, prices: u32) -> Result<(), WireError> {
        let quote = |offer: u8, quantity: u16, price: u32| {
            usize::from(offer) < MAX_MARKET_OFFERS
                && (1..=MAX_TRADE_QUANTITY).contains(&quantity)
                && price > 0
        };
        let valid = match self {
            Self::Inspect => true,
            Self::History { page } => page < 1_000,
            Self::Buy {
                offer,
                quantity,
                unit_price,
            }
            | Self::Sell {
                offer,
                quantity,
                unit_price,
            } => quote(offer, quantity, unit_price),
            Self::Barter { offer, times } => {
                usize::from(offer) < MAX_MARKET_BARTERS && (1..=MAX_BARTER_TIMES).contains(&times)
            }
            Self::Deliver { order, lots } => {
                usize::from(order) < MAX_MARKET_ORDERS && (1..=MAX_ORDER_LOTS).contains(&lots)
            }
        };
        // A trade names the operation revision and the price list it was quoted on.
        let bound = !self.trades() || (revision > 0 && prices > 0);
        (valid && bound && revision <= i64::MAX as u64)
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum MarketResult {
    Ready,
    Applied,
    /// The operation revision is not the next one: refresh before trading again.
    Stale,
    /// Price list or offer changed since the quote; the view carries the current one.
    OfferChanged,
    InsufficientFunds,
    InsufficientStock,
    InventoryFull,
    MerchantNoFunds,
    MerchantStockFull,
    MissingItems,
    /// The revision was already used by a different request.
    Conflict,
    Unavailable,
    /// The supply order took all its lots for this cycle (ECO07).
    OrderFilled,
    /// This character delivered its share of the order for this cycle (ECO07).
    OrderLimit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketOffer {
    pub item_id: String,
    pub stock: u16,
    pub maximum: u16,
    /// Tupi Coins the merchant pays for one unit; zero when it does not buy.
    pub buy_price: u32,
    /// Tupi Coins the player pays for one unit; zero when it does not sell.
    pub sell_price: u32,
    /// Unreserved units in the player's bag.
    pub owned: u16,
    /// ECO07 units per hour: positive produced, negative consumed, zero a plain stock.
    pub per_hour: i16,
    /// The level production refills the stock to; zero when it does not produce.
    pub capacity: u16,
}

/// One supply order this cycle (ECO07): what a lot asks, what it pays, and how much is left.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketOrder {
    pub request: BarterGood,
    /// Tupi Coins per lot, from the merchant's treasury.
    pub reward_coins: u32,
    /// Goods per lot, from the merchant's stock.
    pub rewards: Vec<BarterGood>,
    /// Lots every player together may still deliver this cycle.
    pub lots_left: u16,
    pub lots_per_cycle: u16,
    /// Lots this character delivered this cycle, and its limit.
    pub mine: u16,
    pub mine_limit: u16,
    /// Seconds until this cycle's deadline.
    pub ends_in: u32,
    /// Unreserved units of the requested good in the player's bag.
    pub owned: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BarterGood {
    pub item_id: String,
    pub quantity: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketBarter {
    pub inputs: Vec<BarterGood>,
    pub outputs: Vec<BarterGood>,
}

/// 1 buy, 2 sell, 3 barter, 4 supply order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketReceipt {
    pub revision: u64,
    pub kind: u8,
    pub merchant: String,
    pub item_id: String,
    pub quantity: u16,
    /// The player's coins: received (+) or paid (-).
    pub coins: i64,
    pub unix_seconds: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketView {
    pub epoch: u64,
    pub merchant: String,
    pub prices: u32,
    /// The revision the next trade must name.
    pub revision: u64,
    pub wallet: u64,
    pub wallet_revision: u64,
    pub treasury: u64,
    pub free_slots: u16,
    pub offers: Vec<MarketOffer>,
    pub barters: Vec<MarketBarter>,
    pub orders: Vec<MarketOrder>,
    pub result: MarketResult,
    /// The receipt this request created or replayed.
    pub receipt: Option<MarketReceipt>,
    pub page: u16,
    pub more: bool,
    pub history: Vec<MarketReceipt>,
}

fn key(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 63
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

fn receipt_ok(r: &MarketReceipt) -> bool {
    r.revision > 0
        && r.revision <= i64::MAX as u64
        && (1..=4).contains(&r.kind)
        && key(&r.merchant)
        && key(&r.item_id)
        && r.quantity > 0
}

fn goods_ok(goods: &[BarterGood]) -> bool {
    !goods.is_empty()
        && goods.len() <= MAX_BARTER_GOODS
        && goods.iter().all(|g| g.quantity > 0 && key(&g.item_id))
}

fn order_ok(o: &MarketOrder) -> bool {
    o.request.quantity > 0
        && key(&o.request.item_id)
        && o.rewards.len() <= MAX_ORDER_REWARDS
        && o.rewards.iter().all(|g| g.quantity > 0 && key(&g.item_id))
        && (o.reward_coins > 0 || !o.rewards.is_empty())
        && o.lots_left <= o.lots_per_cycle
        && o.mine <= o.mine_limit
}

impl MarketView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        if self.offers.len() > MAX_MARKET_OFFERS
            || self.barters.len() > MAX_MARKET_BARTERS
            || self.history.len() > MAX_MARKET_HISTORY
            || self.orders.len() > MAX_MARKET_ORDERS
        {
            return Err(WireError::InvalidCount);
        }
        let valid = self.epoch > 0
            && self.prices > 0
            && self.revision > 0
            && [
                self.revision,
                self.wallet,
                self.wallet_revision,
                self.treasury,
            ]
            .iter()
            .all(|v| *v <= i64::MAX as u64)
            && key(&self.merchant)
            && self.offers.iter().all(|o| {
                key(&o.item_id)
                    && o.stock <= o.maximum
                    && o.maximum <= MAX_STOCK
                    && (o.buy_price > 0 || o.sell_price > 0)
                    && o.per_hour.unsigned_abs() <= MAX_PRODUCTION.unsigned_abs()
                    && o.capacity <= o.maximum
            })
            && self.orders.iter().all(order_ok)
            && self
                .barters
                .iter()
                .all(|b| goods_ok(&b.inputs) && goods_ok(&b.outputs))
            && self.receipt.as_ref().is_none_or(receipt_ok)
            && self.history.iter().all(receipt_ok);
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.epoch,
            self.prices,
            self.revision,
            self.wallet,
            self.wallet_revision,
            self.treasury,
            self.free_slots,
            self.result,
            self.page,
            self.more,
        ))?;
        w.append(&self.merchant)?;
        w.append(&(self.offers.len() as u8))?;
        for o in &self.offers {
            w.append(&(
                o.stock,
                o.maximum,
                o.buy_price,
                o.sell_price,
                o.owned,
                o.per_hour,
                o.capacity,
            ))?;
            w.append(&o.item_id)?;
        }
        w.append(&(self.barters.len() as u8))?;
        for b in &self.barters {
            for side in [&b.inputs, &b.outputs] {
                w.append(&(side.len() as u8))?;
                for g in side {
                    w.append(&g.quantity)?;
                    w.append(&g.item_id)?;
                }
            }
        }
        w.append(&(self.orders.len() as u8))?;
        for o in &self.orders {
            w.append(&(
                o.request.quantity,
                o.reward_coins,
                o.lots_left,
                o.lots_per_cycle,
                o.mine,
                o.mine_limit,
                o.ends_in,
                o.owned,
            ))?;
            w.append(&o.request.item_id)?;
            w.append(&(o.rewards.len() as u8))?;
            for g in &o.rewards {
                w.append(&g.quantity)?;
                w.append(&g.item_id)?;
            }
        }
        w.append(&(u8::from(self.receipt.is_some()), self.history.len() as u8))?;
        for r in self.receipt.iter().chain(&self.history) {
            w.append(&(r.revision, r.kind, r.quantity, r.coins, r.unix_seconds))?;
            w.append(&r.merchant)?;
            w.append(&r.item_id)?;
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, prices, revision, wallet, wallet_revision, treasury, free_slots, result) =
            r.take()?;
        let (page, more) = r.take()?;
        let merchant = r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_MARKET_OFFERS {
            return Err(WireError::InvalidCount);
        }
        let mut offers = Vec::with_capacity(count);
        for _ in 0..count {
            let (stock, maximum, buy_price, sell_price, owned, per_hour, capacity) = r.take()?;
            offers.push(MarketOffer {
                item_id: r.take()?,
                stock,
                maximum,
                buy_price,
                sell_price,
                owned,
                per_hour,
                capacity,
            });
        }
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_MARKET_BARTERS {
            return Err(WireError::InvalidCount);
        }
        let mut barters = Vec::with_capacity(count);
        for _ in 0..count {
            barters.push(MarketBarter {
                inputs: goods(r)?,
                outputs: goods(r)?,
            });
        }
        let orders = read_orders(r)?;
        let (present, count): (u8, u8) = r.take()?;
        if present > 1 || usize::from(count) > MAX_MARKET_HISTORY {
            return Err(WireError::InvalidCount);
        }
        let receipt = (present == 1).then(|| read_receipt(r)).transpose()?;
        let history = (0..count)
            .map(|_| read_receipt(r))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            epoch,
            merchant,
            prices,
            revision,
            wallet,
            wallet_revision,
            treasury,
            free_slots,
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
}

fn goods(r: &mut Reader<'_>) -> Result<Vec<BarterGood>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > MAX_BARTER_GOODS {
        return Err(WireError::InvalidCount);
    }
    let mut side = Vec::with_capacity(count);
    for _ in 0..count {
        let quantity = r.take()?;
        side.push(BarterGood {
            quantity,
            item_id: r.take()?,
        });
    }
    Ok(side)
}

fn read_orders(r: &mut Reader<'_>) -> Result<Vec<MarketOrder>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > MAX_MARKET_ORDERS {
        return Err(WireError::InvalidCount);
    }
    let mut orders = Vec::with_capacity(count);
    for _ in 0..count {
        let (quantity, reward_coins, lots_left, lots_per_cycle, mine, mine_limit, ends_in, owned) =
            r.take()?;
        let request = BarterGood {
            quantity,
            item_id: r.take()?,
        };
        let rewards = usize::from(r.take::<u8>()?);
        if rewards > MAX_ORDER_REWARDS {
            return Err(WireError::InvalidCount);
        }
        let mut goods = Vec::with_capacity(rewards);
        for _ in 0..rewards {
            let quantity = r.take()?;
            goods.push(BarterGood {
                quantity,
                item_id: r.take()?,
            });
        }
        orders.push(MarketOrder {
            request,
            reward_coins,
            rewards: goods,
            lots_left,
            lots_per_cycle,
            mine,
            mine_limit,
            ends_in,
            owned,
        });
    }
    Ok(orders)
}

fn read_receipt(r: &mut Reader<'_>) -> Result<MarketReceipt, WireError> {
    let (revision, kind, quantity, coins, unix_seconds) = r.take()?;
    Ok(MarketReceipt {
        revision,
        kind,
        quantity,
        coins,
        unix_seconds,
        merchant: r.take()?,
        item_id: r.take()?,
    })
}
