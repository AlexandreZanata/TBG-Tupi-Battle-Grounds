//! ECO07 regional production catalog: the rate a productive establishment refills (or
//! consumes) a stock row at, and its limited supply orders, with the rule that an order never
//! pays more than the `base_value` it takes (ECO07-A3).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::BackendCatalog;
use super::merchant::{MerchantDef, TradeOfferDef};
use super::types::{BindPolicy, ItemCategory, ItemQty};
use crate::error::{BackendError, BackendResult};

/// Wire bounds of one merchant view (`tbg_world_protocol::MAX_MARKET_ORDERS`).
pub const MAX_MERCHANT_ORDERS: usize = 6;
pub const MAX_ORDER_REWARD_ITEMS: usize = 2;
pub const MAX_PRODUCTION_PER_HOUR: i32 = 10_000;
pub const MAX_ORDER_LOTS: u32 = 500;
pub const MAX_ORDER_CYCLE_HOURS: u32 = 168;
pub const MAX_ORDER_REWARD_COINS: i64 = 10_000;

fn enabled() -> bool {
    true
}

/// How a stock row changes with elapsed time. Stored with the row at `migrate`, so a catalog
/// change applies from that moment and never rewrites production already earned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductionDef {
    /// Units per hour: positive produces up to `capacity`, negative consumes down to zero.
    pub per_hour: i32,
    /// The level production stops at, at most the trade's `maximum_stock`. 0 when consuming.
    #[serde(default)]
    pub capacity: u32,
    /// The availability switch: `false` pauses the row and keeps its stock.
    #[serde(default = "enabled")]
    pub enabled: bool,
}

/// A limited supply order: the establishment asks for goods it consumes and pays coins from
/// its treasury and/or goods from its stock, a bounded number of lots per cycle.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderDef {
    pub id: String,
    /// What one lot delivers. Consumed by the establishment, never put on its shelf.
    pub request: ItemQty,
    /// Tupi Coins paid per lot from the treasury.
    #[serde(default)]
    pub reward_coins: i64,
    /// Goods paid per lot from the merchant's stock.
    #[serde(default)]
    pub reward_items: Vec<ItemQty>,
    /// Lots taken per cycle across every player: the order's own stock and budget.
    pub lots_per_cycle: u32,
    /// Lots one character may deliver per cycle.
    pub lots_per_character: u32,
    /// The cycle length. The current order's deadline is the end of its cycle.
    pub cycle_hours: u32,
}

impl OrderDef {
    /// The order's coin budget for one cycle.
    pub fn budget(&self) -> i64 {
        self.reward_coins
            .saturating_mul(i64::from(self.lots_per_cycle))
    }
}

fn invalid(merchant: &str, what: &str) -> BackendError {
    BackendError::ContentValidation(format!("merchant {merchant}: {what}"))
}

impl BackendCatalog {
    pub(super) fn validate_production(&self, id: &str, trade: &TradeOfferDef) -> BackendResult<()> {
        let Some(production) = trade.production else {
            return Ok(());
        };
        let rate = production.per_hour;
        let bounded = rate != 0 && rate.unsigned_abs() <= MAX_PRODUCTION_PER_HOUR.unsigned_abs();
        let capacity_ok = if rate > 0 {
            (1..=trade.maximum_stock).contains(&production.capacity)
        } else {
            production.capacity == 0
        };
        if !bounded || !capacity_ok {
            return Err(invalid(id, &format!("production of {}", trade.id)));
        }
        Ok(())
    }

    pub(super) fn validate_orders(
        &self,
        id: &str,
        merchant: &MerchantDef,
        keys: &mut BTreeSet<String>,
    ) -> BackendResult<()> {
        if merchant.orders.len() > MAX_MERCHANT_ORDERS {
            return Err(invalid(id, "order count"));
        }
        for order in &merchant.orders {
            if !keys.insert(order.id.clone()) {
                return Err(invalid(id, "duplicate order"));
            }
            self.validate_order_terms(id, merchant, order)?;
        }
        Ok(())
    }

    fn validate_order_terms(
        &self,
        id: &str,
        merchant: &MerchantDef,
        order: &OrderDef,
    ) -> BackendResult<()> {
        let bad = |what: &str| invalid(id, &format!("{what} of {}", order.id));
        let limits = (1..=MAX_ORDER_LOTS).contains(&order.lots_per_cycle)
            && (1..=order.lots_per_cycle).contains(&order.lots_per_character)
            && (1..=MAX_ORDER_CYCLE_HOURS).contains(&order.cycle_hours)
            && (0..=MAX_ORDER_REWARD_COINS).contains(&order.reward_coins)
            && order.reward_items.len() <= MAX_ORDER_REWARD_ITEMS
            && (order.reward_coins > 0 || !order.reward_items.is_empty());
        if !limits {
            return Err(bad("limits"));
        }
        // The request is consumed: an item the merchant stocks would bypass its shelf.
        let request = self
            .items
            .get(&order.request.item_id)
            .filter(|_| merchant.trade(&order.request.item_id).is_none())
            .filter(|item| {
                item.stackable
                    && item.bind_policy == BindPolicy::None
                    && item.base_value > 0
                    && matches!(
                        item.category,
                        ItemCategory::Resource
                            | ItemCategory::Consumable
                            | ItemCategory::RareCollectible
                    )
            })
            .filter(|_| (1..=99).contains(&order.request.qty))
            .ok_or_else(|| bad("request"))?;
        let mut seen = BTreeSet::new();
        let mut paid = order.reward_coins;
        for part in &order.reward_items {
            // Reward goods come off the shelf, so each must be one of the merchant's trades.
            let item = self
                .items
                .get(&part.item_id)
                .filter(|_| merchant.trade(&part.item_id).is_some())
                .filter(|_| seen.insert(part.item_id.as_str()))
                .filter(|_| (1..=99).contains(&part.qty))
                .ok_or_else(|| bad("reward"))?;
            paid += item.base_value * i64::from(part.qty);
        }
        // ECO07-A3: a lot never pays more than the value it takes. Every system merchant sells
        // at or above `base_value`, so buying goods to fill an order can never earn anything.
        if paid > request.base_value * i64::from(order.request.qty) {
            return Err(bad("an overpaying reward"));
        }
        Ok(())
    }
}
