//! Resolve shop offers and recipes from the active, immutable catalog at command admission.

use tbg_world_backend::content::{
    BackendCatalog, CraftingRecipeDef, CraftingStationDef, ExchangeOfferDef, ExchangeResource,
    ItemQty, NpcShopDef,
};

use super::Request;

#[derive(Clone, Copy)]
pub(super) enum Vendor<'a> {
    Shop(&'a NpcShopDef),
    Station(&'a CraftingStationDef),
}

impl<'a> Vendor<'a> {
    pub(super) fn id(self) -> &'a str {
        match self {
            Self::Shop(value) => &value.id,
            Self::Station(value) => &value.id,
        }
    }

    pub(super) fn location(self) -> (&'a str, &'a str, i32, i32, u32) {
        match self {
            Self::Shop(shop) => (
                &shop.name,
                &shop.region_id,
                shop.x_cm,
                shop.z_cm,
                shop.interaction_radius_cm,
            ),
            Self::Station(station) => (
                &station.name,
                &station.region_id,
                station.x_cm,
                station.z_cm,
                station.interaction_radius_cm,
            ),
        }
    }

    fn distance_in_range(self, request: &Request) -> Option<i128> {
        let (_, region, x, z, radius) = self.location();
        if region != request.region {
            return None;
        }
        let dx = i128::from(x) - i128::from(request.x_cm);
        let dz = i128::from(z) - i128::from(request.z_cm);
        let squared = dx * dx + dz * dz;
        (squared <= i128::from(radius).pow(2)).then_some(squared)
    }

    pub(super) fn pick(request: &'a Request, id: Option<&str>) -> Option<Self> {
        let catalog = &request.catalog;
        catalog
            .shops
            .values()
            .map(Self::Shop)
            .chain(catalog.stations.values().map(Self::Station))
            .filter(|vendor| id.is_none_or(|id| vendor.id() == id))
            .filter_map(|vendor| vendor.distance_in_range(request).map(|dist| (dist, vendor)))
            .min_by_key(|(dist, vendor)| (*dist, matches!(vendor, Self::Station(_)), vendor.id()))
            .map(|(_, vendor)| vendor)
    }

    pub(super) fn entries(self, catalog: &'a BackendCatalog) -> Vec<Terms<'a>> {
        match self {
            Self::Shop(shop) => {
                let legacy = shop.offers.iter().map(|offer| {
                    let item = &catalog.items[&offer.item_id];
                    Terms {
                        id: &item.id,
                        name: &item.name,
                        revision: revision(catalog, shop.price_revision),
                        level: item.required_level,
                        coins_cost: offer.buy_price,
                        outputs: vec![ItemQty {
                            item_id: item.id.clone(),
                            qty: 1,
                        }],
                        stock: offer.initial_stock.map(Stock::Legacy),
                        ..Terms::empty()
                    }
                });
                legacy
                    .chain(shop.exchanges.iter().map(|offer| {
                        let (inputs, coins_cost) = resources(&offer.inputs);
                        let (outputs, coins_payout) = resources(&offer.outputs);
                        Terms {
                            id: &offer.id,
                            name: &offer.name,
                            revision: revision(catalog, offer.revision),
                            level: offer.required_level,
                            inputs,
                            outputs,
                            coins_cost,
                            coins_payout,
                            stock: offer.initial_stock.map(|quantity| Stock::Exchange {
                                quantity,
                                restock: offer.restock_seconds,
                            }),
                            exchange: Some(offer),
                            ..Terms::empty()
                        }
                    }))
                    .collect()
            }
            Self::Station(station) => catalog
                .recipes
                .values()
                .filter(|recipe| {
                    recipe
                        .station_id
                        .as_deref()
                        .is_none_or(|id| id == station.id)
                })
                .map(|recipe| Terms {
                    id: &recipe.id,
                    name: &recipe.name,
                    revision: revision(catalog, recipe.revision.max(1)),
                    level: recipe.required_level,
                    inputs: recipe.inputs.clone(),
                    outputs: vec![ItemQty {
                        item_id: recipe.output_item_id.clone(),
                        qty: recipe.output_qty,
                    }],
                    coins_cost: recipe.cost_tokens,
                    recipe: Some(recipe),
                    ..Terms::empty()
                })
                .collect(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Stock {
    Legacy(u32),
    Exchange { quantity: u32, restock: Option<u32> },
}

pub(super) struct Terms<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub revision: u64,
    pub level: u32,
    pub inputs: Vec<ItemQty>,
    pub outputs: Vec<ItemQty>,
    pub coins_cost: i64,
    pub coins_payout: i64,
    pub stock: Option<Stock>,
    pub exchange: Option<&'a ExchangeOfferDef>,
    pub recipe: Option<&'a CraftingRecipeDef>,
}

impl Terms<'_> {
    fn empty() -> Self {
        Self {
            id: "",
            name: "",
            revision: 0,
            level: 1,
            inputs: Vec::new(),
            outputs: Vec::new(),
            coins_cost: 0,
            coins_payout: 0,
            stock: None,
            exchange: None,
            recipe: None,
        }
    }
}

fn revision(catalog: &BackendCatalog, local: u32) -> u64 {
    (u64::from(catalog.revision) << 32) | u64::from(local)
}

fn resources(resources: &[ExchangeResource]) -> (Vec<ItemQty>, i64) {
    let mut items = Vec::new();
    let mut coins = 0;
    for resource in resources {
        match resource {
            ExchangeResource::Item { id, quantity } => items.push(ItemQty {
                item_id: id.clone(),
                qty: *quantity,
            }),
            ExchangeResource::Currency { quantity, .. } => coins = i64::from(*quantity),
        }
    }
    (items, coins)
}
