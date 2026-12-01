//! Global fixed-price marketplace with persistent escrow, bounded pagination, and fee sink (`BE012`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{BackendCatalog, ItemCategory};
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, ListingId, OperationId, TimestampMs, Uuid128};

pub const MAX_MARKET_PAGE_LIMIT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListingStatus {
    Active,
    Sold,
    Cancelled,
    /// Past its expiry and not yet reclaimed: the goods are still in escrow.
    Expired,
    /// Expired and given back to the seller; terminal.
    Reclaimed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarketSort {
    PriceAsc,
    PriceDesc,
    NewestFirst,
}

/// Fixed-price marketplace listing (`tbg_origins.market_listings` + `market_escrow`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketListing {
    pub listing_id: ListingId,
    pub seller_id: CharacterId,
    pub item_id: String,
    pub quantity: u32,
    pub instance_id: Option<ItemInstanceId>,
    pub total_price: i64,
    pub status: ListingStatus,
    pub created_at_ms: TimestampMs,
    pub expires_at_ms: TimestampMs,
}

/// Immutable completed marketplace sale (`tbg_origins.market_transactions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketTransaction {
    pub market_tx_id: Uuid128,
    pub listing_id: ListingId,
    pub buyer_id: CharacterId,
    pub seller_id: CharacterId,
    pub gross_price: i64,
    pub fee_amount: i64,
    pub net_seller_amount: i64,
    pub operation_id: OperationId,
    pub created_at_ms: TimestampMs,
}

/// Paginated marketplace filter query (enforcing `limit <= 50`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketSearchQuery {
    pub item_id: Option<String>,
    pub category: Option<ItemCategory>,
    pub min_price: Option<i64>,
    pub max_price: Option<i64>,
    pub sort: Option<MarketSort>,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketSearchPage {
    pub total_matches: usize,
    pub items: Vec<MarketListing>,
}

/// Global marketplace store with escrow integrity and bounded indexed search.
#[derive(Debug, Default, Clone)]
pub struct MarketplaceStore {
    pub listings: BTreeMap<ListingId, MarketListing>,
    pub transactions: Vec<MarketTransaction>,
}

impl MarketplaceStore {
    /// Executes bounded paginated search over active non-expired listings.
    pub fn search(
        &self,
        catalog: &BackendCatalog,
        query: &MarketSearchQuery,
        now_ms: TimestampMs,
    ) -> BackendResult<MarketSearchPage> {
        let limit = if query.limit == 0 {
            20
        } else if query.limit > MAX_MARKET_PAGE_LIMIT {
            return Err(BackendError::InvalidInput(format!(
                "market page limit {} exceeds max {MAX_MARKET_PAGE_LIMIT}",
                query.limit
            )));
        } else {
            query.limit
        };

        let mut matched: Vec<MarketListing> = self
            .listings
            .values()
            .filter(|l| l.status == ListingStatus::Active && now_ms < l.expires_at_ms)
            .filter(|l| query.item_id.as_ref().is_none_or(|id| &l.item_id == id))
            .filter(|l| query.min_price.is_none_or(|min| l.total_price >= min))
            .filter(|l| query.max_price.is_none_or(|max| l.total_price <= max))
            .filter(|l| {
                query.category.is_none_or(|cat| {
                    catalog
                        .items
                        .get(&l.item_id)
                        .is_some_and(|def| def.category == cat)
                })
            })
            .cloned()
            .collect();

        match query.sort.unwrap_or(MarketSort::PriceAsc) {
            MarketSort::PriceAsc => matched.sort_by_key(|l| (l.total_price, l.created_at_ms)),
            MarketSort::PriceDesc => matched.sort_by(|a, b| {
                b.total_price
                    .cmp(&a.total_price)
                    .then_with(|| a.created_at_ms.cmp(&b.created_at_ms))
            }),
            MarketSort::NewestFirst => {
                matched.sort_by_key(|listing| std::cmp::Reverse(listing.created_at_ms))
            }
        }

        let total_matches = matched.len();
        let items = matched.into_iter().skip(query.offset).take(limit).collect();
        Ok(MarketSearchPage {
            total_matches,
            items,
        })
    }
}
