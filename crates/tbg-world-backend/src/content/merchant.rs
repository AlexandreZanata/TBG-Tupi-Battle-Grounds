//! ECO02 Universal NPC Commerce catalog: a merchant bound to one city counter, its owner,
//! treasury, finite shared stock, explicit prices and material barters, with the rule that no
//! system offer can ever raise what a player holds (coins plus items at `base_value`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::BackendCatalog;
use super::production::{OrderDef, ProductionDef};
use super::types::{BindPolicy, ItemCategory, ItemQty};
use crate::error::{BackendError, BackendResult};

/// Wire bounds of one merchant view (`tbg_world_protocol::MAX_MARKET_OFFERS` and barters).
pub const MAX_MERCHANT_TRADES: usize = 32;
pub const MAX_MERCHANT_BARTERS: usize = 12;
pub const MAX_BARTER_SIDE: usize = 3;
pub const MAX_MERCHANT_STOCK: u32 = 9_999;
pub const MAX_INITIAL_TREASURY: i64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MerchantOwnerType {
    System,
    Player,
    Clan,
}

impl MerchantOwnerType {
    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Player => "player",
            Self::Clan => "clan",
        }
    }
}

/// Prices come from the catalog; owner-set prices are a later mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PricingMode {
    Catalog,
}

/// One stock per merchant and world, shared by every customer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StockMode {
    Shared,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MerchantDef {
    /// The `SettlementService` id of the counter; its marker is the merchant's only position.
    pub service_id: String,
    pub owner_type: MerchantOwnerType,
    #[serde(default)]
    pub owner_id: Option<String>,
    pub currency_key: String,
    pub pricing_mode: PricingMode,
    pub stock_mode: StockMode,
    /// Funded once, at the first migration, from the `merchant_funding` issuance source.
    pub initial_treasury: i64,
    pub trades: Vec<TradeOfferDef>,
    #[serde(default)]
    pub barters: Vec<BarterOfferDef>,
    /// ECO07 limited supply orders (the counter's `orders` tab).
    #[serde(default)]
    pub orders: Vec<OrderDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeOfferDef {
    pub id: String,
    pub item_id: String,
    /// Tupi Coins the merchant pays the player for one unit. Absent: the merchant does not buy.
    #[serde(default)]
    pub merchant_buy_price: Option<i64>,
    /// Tupi Coins the player pays the merchant for one unit. Absent: the merchant does not sell.
    #[serde(default)]
    pub merchant_sell_price: Option<i64>,
    /// Seeded once per world; a restart never refills it.
    pub initial_stock: u32,
    /// The merchant stops buying an item whose stock reached this.
    pub maximum_stock: u32,
    /// ECO07: the establishment refills (or consumes) this stock with elapsed time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production: Option<ProductionDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarterOfferDef {
    pub id: String,
    /// Given by the player into the merchant's stock.
    pub inputs: Vec<ItemQty>,
    /// Taken from the merchant's stock by the player.
    pub outputs: Vec<ItemQty>,
}

impl MerchantDef {
    pub fn trade(&self, item_id: &str) -> Option<&TradeOfferDef> {
        self.trades.iter().find(|t| t.item_id == item_id)
    }
}

fn invalid(merchant: &str, what: &str) -> BackendError {
    BackendError::ContentValidation(format!("merchant {merchant}: {what}"))
}

fn key_ok(key: &str) -> bool {
    let mut bytes = key.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && key.len() <= 64
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl BackendCatalog {
    pub(super) fn validate_merchants(&self) -> BackendResult<()> {
        let mut services = BTreeSet::new();
        for shop in self.shops.values() {
            let Some(merchant) = &shop.merchant else {
                if shop.interaction_radius_cm == 0 {
                    return Err(invalid(&shop.id, "a shop needs a position or a counter"));
                }
                continue;
            };
            // One position: a merchant stands at its counter, never at legacy coordinates.
            if !shop.offers.is_empty() || shop.interaction_radius_cm != 0 || !key_ok(&shop.id) {
                return Err(invalid(&shop.id, "legacy position or offers on a merchant"));
            }
            if !key_ok(&merchant.service_id) || !services.insert(merchant.service_id.as_str()) {
                return Err(invalid(&shop.id, "service binding"));
            }
            if merchant.owner_type != MerchantOwnerType::System || merchant.owner_id.is_some() {
                return Err(invalid(&shop.id, "only system-owned merchants exist yet"));
            }
            if merchant.currency_key != "reward_token"
                || !(0..=MAX_INITIAL_TREASURY).contains(&merchant.initial_treasury)
            {
                return Err(invalid(&shop.id, "currency or treasury"));
            }
            self.validate_trades(&shop.id, merchant)?;
            self.validate_barters(&shop.id, merchant)?;
            let mut keys: BTreeSet<String> = merchant.trades.iter().map(|t| t.id.clone()).collect();
            keys.extend(merchant.barters.iter().map(|b| b.id.clone()));
            self.validate_orders(&shop.id, merchant, &mut keys)?;
        }
        Ok(())
    }

    fn validate_trades(&self, id: &str, merchant: &MerchantDef) -> BackendResult<()> {
        if merchant.trades.is_empty() || merchant.trades.len() > MAX_MERCHANT_TRADES {
            return Err(invalid(id, "trade count"));
        }
        let mut keys = BTreeSet::new();
        let mut items = BTreeSet::new();
        for trade in &merchant.trades {
            if !key_ok(&trade.id) || !keys.insert(&trade.id) || !items.insert(&trade.item_id) {
                return Err(invalid(id, "duplicate trade"));
            }
            let item = self
                .items
                .get(&trade.item_id)
                .ok_or_else(|| invalid(id, "unknown item"))?;
            let tradable = item.stackable
                && item.bind_policy == BindPolicy::None
                && matches!(
                    item.category,
                    ItemCategory::Resource
                        | ItemCategory::Consumable
                        | ItemCategory::RareCollectible
                );
            if !tradable || item.base_value <= 0 {
                return Err(invalid(id, &format!("{} cannot be traded", trade.item_id)));
            }
            if trade.initial_stock > trade.maximum_stock || trade.maximum_stock > MAX_MERCHANT_STOCK
            {
                return Err(invalid(id, &format!("stock bounds of {}", trade.id)));
            }
            // ECO02-A1: the merchant pays at most the item's value and charges at least it,
            // so buying and selling back can never earn coins.
            let buy = trade.merchant_buy_price;
            let sell = trade.merchant_sell_price;
            let fair = (buy.is_some() || sell.is_some())
                && buy.is_none_or(|p| p > 0 && p <= item.base_value)
                && sell.is_none_or(|p| p >= item.base_value)
                && buy.zip(sell).is_none_or(|(b, s)| b < s);
            if !fair {
                return Err(invalid(
                    id,
                    &format!("prices of {} allow arbitrage", trade.id),
                ));
            }
            self.validate_production(id, trade)?;
        }
        Ok(())
    }

    fn validate_barters(&self, id: &str, merchant: &MerchantDef) -> BackendResult<()> {
        if merchant.barters.len() > MAX_MERCHANT_BARTERS {
            return Err(invalid(id, "barter count"));
        }
        let mut keys: BTreeSet<&str> = merchant.trades.iter().map(|t| t.id.as_str()).collect();
        for barter in &merchant.barters {
            if !key_ok(&barter.id) || !keys.insert(&barter.id) {
                return Err(invalid(id, "duplicate barter"));
            }
            let value = |side: &[ItemQty]| -> BackendResult<i64> {
                let mut seen = BTreeSet::new();
                if side.is_empty() || side.len() > MAX_BARTER_SIDE {
                    return Err(invalid(id, &format!("sides of {}", barter.id)));
                }
                side.iter().try_fold(0i64, |sum, part| {
                    // Every barter good has a stock row: it must be one of the merchant's trades.
                    let known =
                        merchant.trade(&part.item_id).is_some() && seen.insert(&part.item_id);
                    let item = self.items.get(&part.item_id).filter(|_| known);
                    match item {
                        Some(item) if (1..=99).contains(&part.qty) => {
                            Ok(sum + item.base_value * i64::from(part.qty))
                        }
                        _ => Err(invalid(id, &format!("goods of {}", barter.id))),
                    }
                })
            };
            let given = value(&barter.inputs)?;
            let taken = value(&barter.outputs)?;
            let crossing = barter
                .inputs
                .iter()
                .any(|i| barter.outputs.iter().any(|o| o.item_id == i.item_id));
            // ECO02-A1: a barter never returns more value than it takes.
            if crossing || taken > given {
                return Err(invalid(
                    id,
                    &format!("{} returns more than it takes", barter.id),
                ));
            }
        }
        Ok(())
    }
}
