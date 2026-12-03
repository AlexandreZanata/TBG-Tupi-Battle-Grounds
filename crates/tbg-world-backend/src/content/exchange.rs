//! Mixed NPC offer definitions and a conservative exchange-cycle check.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::error::{BackendError, BackendResult};

use super::{BackendCatalog, ItemDef, NpcShopDef};

pub const MAX_EXCHANGE_COMPONENTS: usize = 5;
const MAX_UNITS: u32 = 10_000;
const MAX_RESTOCK_SECONDS: u32 = 30 * 86_400;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExchangeResource {
    Item { id: String, quantity: u32 },
    Currency { id: String, quantity: u32 },
}

impl ExchangeResource {
    pub(crate) fn key(&self) -> (&str, bool) {
        match self {
            Self::Item { id, .. } => (id, false),
            Self::Currency { id, .. } => (id, true),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeOfferDef {
    pub id: String,
    pub name: String,
    pub revision: u32,
    pub inputs: Vec<ExchangeResource>,
    pub outputs: Vec<ExchangeResource>,
    #[serde(default)]
    pub initial_stock: Option<u32>,
    #[serde(default)]
    pub restock_seconds: Option<u32>,
    #[serde(default)]
    pub per_player_limit: Option<u32>,
    #[serde(default)]
    pub per_day_limit: Option<u32>,
    #[serde(default = "default_level")]
    pub required_level: u32,
    #[serde(default)]
    pub required_event: Option<String>,
    #[serde(default)]
    pub starts_at_unix_seconds: Option<i64>,
    #[serde(default)]
    pub ends_at_unix_seconds: Option<i64>,
}

const fn default_level() -> u32 {
    1
}

impl ItemDef {
    pub(crate) fn market_value(&self) -> i64 {
        self.exchange_value
            .map_or(self.base_value, i64::from)
            .max(1)
    }
}

impl BackendCatalog {
    pub(super) fn validate_exchanges(&self, shop: &NpcShopDef) -> BackendResult<()> {
        let mut ids: BTreeSet<_> = shop
            .offers
            .iter()
            .map(|offer| offer.item_id.as_str())
            .collect();
        for offer in &shop.exchanges {
            let invalid = || {
                BackendError::ContentValidation(format!(
                    "invalid exchange {} in shop {}",
                    offer.id, shop.id
                ))
            };
            if !ids.insert(&offer.id)
                || !valid_key(&offer.id)
                || offer.name.is_empty()
                || offer.name.len() > 64
                || offer.revision == 0
                || offer.inputs.is_empty()
                || offer.outputs.is_empty()
                || offer.inputs.len() + offer.outputs.len() > MAX_EXCHANGE_COMPONENTS
                || !(1..=100).contains(&offer.required_level)
                || invalid_limits(offer)
                || !quote_labels_fit(
                    [&shop.id, &shop.name, &offer.id, &offer.name],
                    offer.inputs.iter().chain(&offer.outputs).filter_map(
                        |resource| match resource {
                            ExchangeResource::Item { id, .. } => Some(id.as_str()),
                            ExchangeResource::Currency { .. } => None,
                        },
                    ),
                )
            {
                return Err(invalid());
            }
            let input_value = self
                .exchange_value(&offer.inputs, true)
                .ok_or_else(&invalid)?;
            let output_value = self
                .exchange_value(&offer.outputs, false)
                .ok_or_else(&invalid)?;
            if input_value < output_value
                || offer.inputs.iter().any(|input| {
                    offer
                        .outputs
                        .iter()
                        .any(|output| input.key() == output.key())
                })
            {
                return Err(BackendError::ContentValidation(format!(
                    "exchange {} in shop {} creates appraised value or returns one of its inputs",
                    offer.id, shop.id
                )));
            }
        }
        Ok(())
    }

    fn exchange_value(&self, resources: &[ExchangeResource], input: bool) -> Option<i128> {
        let mut keys = BTreeSet::new();
        let mut total = 0;
        for resource in resources {
            if !keys.insert(resource.key()) {
                return None;
            }
            let (quantity, price) = match resource {
                ExchangeResource::Item { id, quantity } => {
                    let item = self.items.get(id)?;
                    if input && !item.stackable {
                        return None;
                    }
                    (*quantity, item.market_value())
                }
                ExchangeResource::Currency { id, quantity } if id == "tupi_coin" => (*quantity, 1),
                ExchangeResource::Currency { .. } => return None,
            };
            if !(1..=MAX_UNITS).contains(&quantity) {
                return None;
            }
            total += i128::from(quantity) * i128::from(price);
        }
        Some(total)
    }

    pub(super) fn validate_trade_recipe_cycles(&self) -> BackendResult<()> {
        let mut spendable: BTreeSet<_> = self
            .shops
            .values()
            .flat_map(|shop| &shop.exchanges)
            .flat_map(|offer| &offer.inputs)
            .filter_map(|resource| match resource {
                ExchangeResource::Item { id, .. } => Some(id.as_str()),
                ExchangeResource::Currency { .. } => None,
            })
            .collect();

        // A recipe can create value as labor. Its inputs must cover its output's appraisal if
        // that output can feed a trade, including through later recipes in the chain.
        loop {
            let previous = spendable.len();
            for recipe in self
                .recipes
                .values()
                .filter(|recipe| recipe.upgrade_target_item_id.is_none())
            {
                if !spendable.contains(recipe.output_item_id.as_str()) {
                    continue;
                }
                let inputs =
                    recipe
                        .inputs
                        .iter()
                        .fold(i128::from(recipe.cost_tokens), |sum, item| {
                            sum + i128::from(self.items[&item.item_id].market_value())
                                * i128::from(item.qty)
                        });
                let outputs = i128::from(self.items[&recipe.output_item_id].market_value())
                    * i128::from(recipe.output_qty);
                if inputs < outputs {
                    return Err(BackendError::ContentValidation(format!(
                        "recipe {} creates appraised value redeemable through NPC commerce",
                        recipe.id
                    )));
                }
                spendable.extend(recipe.inputs.iter().map(|item| item.item_id.as_str()));
            }
            if spendable.len() == previous {
                return Ok(());
            }
        }
    }
}

pub(super) fn valid_key(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn invalid_limits(offer: &ExchangeOfferDef) -> bool {
    [
        offer.initial_stock,
        offer.per_player_limit,
        offer.per_day_limit,
    ]
    .into_iter()
    .flatten()
    .any(|value| !(1..=MAX_UNITS).contains(&value))
        || offer.restock_seconds.is_some_and(|seconds| {
            offer.initial_stock.is_none() || !(1..=MAX_RESTOCK_SECONDS).contains(&seconds)
        })
        || offer
            .required_event
            .as_deref()
            .is_some_and(|event| !valid_key(event))
        || [offer.starts_at_unix_seconds, offer.ends_at_unix_seconds]
            .into_iter()
            .flatten()
            .any(|time| !(0..=253_402_300_799).contains(&time))
        || matches!((offer.starts_at_unix_seconds, offer.ends_at_unix_seconds), (Some(start), Some(end)) if start >= end)
}

/// Leave space for five numeric resource rows and the longest serialized
/// wallet, stock, pending-craft receipt, and status fields in a 990-byte control.
pub(super) fn quote_labels_fit<'a>(
    labels: [&'a str; 4],
    item_ids: impl Iterator<Item = &'a str>,
) -> bool {
    const LABEL_BYTES: usize = 247;
    labels
        .into_iter()
        .chain(item_ids)
        .filter_map(|label| serde_json::to_string(label).ok())
        .map(|label| label.len() - 2)
        .sum::<usize>()
        <= LABEL_BYTES
}
