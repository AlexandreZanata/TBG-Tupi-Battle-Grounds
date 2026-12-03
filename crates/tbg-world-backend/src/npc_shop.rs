//! NPC merchant runtime stock tracking, proximity checks, and price revision validation (`BE010`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{BackendCatalog, NpcShopDef};
use crate::error::{BackendError, BackendResult};
use crate::progression::CharacterProfile;

/// Runtime stock of one offer: remaining = configured cap minus limited-stock sales.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OfferStock {
    /// Cap from the active content revision; `None` means unlimited.
    configured: Option<u32>,
    /// Units sold while the offer was limited. Kept across config changes, removals and rollbacks
    /// so republishing or rolling back content never refills stock.
    sold_limited: u32,
    /// False while the active revision does not offer it.
    offered: bool,
}

impl OfferStock {
    fn remaining(&self) -> Option<u32> {
        self.configured
            .map(|cap| cap.saturating_sub(self.sold_limited))
    }
}

/// Mutable runtime stock table synchronized with `tbg_origins.npc_shop_stock`.
#[derive(Debug, Default, Clone)]
pub struct NpcShopState {
    /// `(shop_id, item_id) -> offer stock`.
    stock: BTreeMap<(String, String), OfferStock>,
    /// Active price revisions per shop (updated on live content revision).
    price_revisions: BTreeMap<String, u32>,
}

/// Summary of an NPC buy/sell settlement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcCommerceReceipt {
    pub shop_id: String,
    pub item_id: String,
    pub quantity: u32,
    pub total_tokens: i64,
    pub price_revision: u32,
}

impl NpcShopState {
    pub fn from_catalog(catalog: &BackendCatalog) -> Self {
        let mut state = Self::default();
        state.sync_with_catalog(catalog);
        state
    }

    /// Applies an activated (published or rolled-back) revision: every offer takes its configured
    /// cap (limited or unlimited), remaining stock stays consistent with past limited sales, offers
    /// the revision drops stop selling, and price revisions match the revision exactly.
    pub fn sync_with_catalog(&mut self, catalog: &BackendCatalog) {
        self.price_revisions = catalog
            .shops
            .values()
            .map(|shop| (shop.id.clone(), shop.price_revision))
            .collect();
        for offer in self.stock.values_mut() {
            offer.offered = false;
        }
        for shop in catalog.shops.values() {
            for offer in &shop.offers {
                let entry = self
                    .stock
                    .entry((shop.id.clone(), offer.item_id.clone()))
                    .or_insert(OfferStock {
                        configured: offer.initial_stock,
                        sold_limited: 0,
                        offered: true,
                    });
                entry.configured = offer.initial_stock;
                entry.offered = true;
            }
        }
    }

    /// Validates region, proximity radius, and `price_revision`.
    pub fn validate_access<'a>(
        &self,
        catalog: &'a BackendCatalog,
        profile: &CharacterProfile,
        shop_id: &str,
        expected_price_revision: u32,
    ) -> BackendResult<&'a NpcShopDef> {
        let shop = catalog
            .shops
            .get(shop_id)
            .ok_or_else(|| BackendError::NotFound(format!("npc shop {shop_id}")))?;
        if shop.merchant.is_some() {
            // ECO02: a merchant trades only at its city counter, through the Origins authority.
            return Err(BackendError::OutOfRange(format!(
                "merchant {shop_id} trades at its city counter"
            )));
        }
        if profile.region_id != shop.region_id {
            return Err(BackendError::OutOfRange(format!(
                "character in region {}, shop {} is in {}",
                profile.region_id, shop_id, shop.region_id
            )));
        }
        if !profile.within_radius_cm(shop.x_cm, shop.z_cm, shop.interaction_radius_cm) {
            return Err(BackendError::OutOfRange(format!(
                "character outside interaction radius of shop {shop_id}"
            )));
        }
        let current_rev = self
            .price_revisions
            .get(shop_id)
            .copied()
            .unwrap_or(shop.price_revision);
        if expected_price_revision != current_rev {
            return Err(BackendError::PriceRevisionMismatch {
                expected: current_rev,
                actual: expected_price_revision,
            });
        }
        Ok(shop)
    }

    /// Checks and decrements limited stock if configured.
    pub fn reserve_stock(&mut self, shop_id: &str, item_id: &str, qty: u32) -> BackendResult<()> {
        let entry = self
            .stock
            .get_mut(&(shop_id.to_string(), item_id.to_string()))
            .filter(|offer| offer.offered)
            .ok_or_else(|| BackendError::NotFound(format!("offer {item_id} in shop {shop_id}")))?;
        if let Some(remaining) = entry.remaining() {
            if remaining < qty {
                return Err(BackendError::InsufficientStock {
                    shop_id: shop_id.to_string(),
                    item_id: item_id.to_string(),
                    remaining,
                });
            }
            entry.sold_limited += qty;
        }
        Ok(())
    }

    /// `None` when the offer is not sold; `Some(None)` when unlimited.
    pub fn remaining_stock(&self, shop_id: &str, item_id: &str) -> Option<Option<u32>> {
        self.stock
            .get(&(shop_id.to_string(), item_id.to_string()))
            .filter(|offer| offer.offered)
            .map(OfferStock::remaining)
    }
}
