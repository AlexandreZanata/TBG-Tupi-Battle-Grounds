//! Global fixed-price marketplace listings, escrow, fee sink settlement, and search (`BE009`, `BE012`).

use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, ListingId, OperationId, TimestampMs, Uuid128};
use crate::items::ItemLocation;
use crate::marketplace::{
    ListingStatus, MarketListing, MarketSearchPage, MarketSearchQuery, MarketTransaction,
};
use crate::transactions::{DomainEvent, ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::{char_actor, stackable_item};

impl BackendEngine {
    pub fn market_list_stack(
        &mut self,
        seller_id: CharacterId,
        item_id: &str,
        qty: u32,
        total_price: i64,
        ttl_ms: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<ListingId> {
        self.ensure_db_available()?;
        if qty == 0 || total_price <= 0 || ttl_ms == 0 {
            return Err(BackendError::InvalidInput("invalid listing params".into()));
        }
        self.maybe_maintain(now_ms);
        self.ensure_listing_room(seller_id, ttl_ms)?;
        let actor = char_actor(seller_id);
        let fp = fingerprint_payload(
            "market_list_stack",
            &(seller_id, item_id, qty, total_price, ttl_ms),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        stackable_item(self.content.active(), item_id)?;
        self.inventories
            .get_mut(&seller_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_stack(item_id, qty)?;
        let listing_id = Uuid128::random_v4()?;
        self.marketplace.listings.insert(
            listing_id,
            MarketListing {
                listing_id,
                seller_id,
                item_id: item_id.to_string(),
                quantity: qty,
                instance_id: None,
                total_price,
                status: ListingStatus::Active,
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(ttl_ms),
            },
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{seller_id}"),
            "market_list_stack",
            fp,
            &listing_id,
            now_ms,
        )?;
        Ok(listing_id)
    }

    pub fn market_list_instance(
        &mut self,
        seller_id: CharacterId,
        instance_id: ItemInstanceId,
        total_price: i64,
        ttl_ms: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<ListingId> {
        self.ensure_db_available()?;
        if total_price <= 0 || ttl_ms == 0 {
            return Err(BackendError::InvalidInput(
                "invalid listing price or ttl".into(),
            ));
        }
        self.maybe_maintain(now_ms);
        self.ensure_listing_room(seller_id, ttl_ms)?;
        let actor = char_actor(seller_id);
        let fp = fingerprint_payload(
            "market_list_instance",
            &(seller_id, instance_id, total_price, ttl_ms),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let inst = self
            .items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("instance not found".into()))?;
        if inst.bound {
            return Err(BackendError::ItemUnavailable(
                "bound item cannot be listed".into(),
            ));
        }
        let item_id = inst.item_id.clone();
        self.inventories
            .get_mut(&seller_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_instance(instance_id)?;
        let listing_id = Uuid128::random_v4()?;
        self.items.move_instance(
            instance_id,
            Some(seller_id),
            ItemLocation::MarketEscrow {
                listing_id,
                seller_id,
            },
        )?;
        self.marketplace.listings.insert(
            listing_id,
            MarketListing {
                listing_id,
                seller_id,
                item_id,
                quantity: 1,
                instance_id: Some(instance_id),
                total_price,
                status: ListingStatus::Active,
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(ttl_ms),
            },
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{seller_id}"),
            "market_list_instance",
            fp,
            &listing_id,
            now_ms,
        )?;
        Ok(listing_id)
    }

    pub fn market_search(
        &self,
        query: &MarketSearchQuery,
        now_ms: TimestampMs,
    ) -> BackendResult<MarketSearchPage> {
        self.marketplace.search(self.catalog(), query, now_ms)
    }

    /// Atomically purchases a fixed-price listing; second concurrent buyer receives `InvalidState`/`Expired`.
    pub fn market_buy(
        &mut self,
        buyer_id: CharacterId,
        listing_id: ListingId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<MarketTransaction> {
        self.ensure_db_available()?;
        let actor = char_actor(buyer_id);
        let fp = fingerprint_payload("market_buy", &(buyer_id, listing_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let listing = self
            .marketplace
            .listings
            .get(&listing_id)
            .ok_or_else(|| BackendError::NotFound("listing not found".into()))?
            .clone();
        if listing.status != ListingStatus::Active {
            return Err(BackendError::InvalidState(format!(
                "listing not active ({:?})",
                listing.status
            )));
        }
        if now_ms >= listing.expires_at_ms {
            if let Some(l) = self.marketplace.listings.get_mut(&listing_id) {
                l.status = ListingStatus::Expired;
            }
            return Err(BackendError::Expired("listing expired".into()));
        }
        if listing.seller_id == buyer_id {
            return Err(BackendError::SelfActionForbidden(
                "cannot buy own listing".into(),
            ));
        }

        // Pre-validate buyer space & funds before mutating listing or ledger.
        let catalog = self.content.active().clone();
        let buyer_inv = self
            .inventories
            .get(&buyer_id)
            .ok_or_else(|| BackendError::NotFound("buyer inventory".into()))?;
        if listing.instance_id.is_some() {
            if buyer_inv.free_slot_index().is_none() {
                return Err(BackendError::InventoryFull);
            }
        } else if !buyer_inv.can_fit_stack(&catalog, &listing.item_id, listing.quantity)? {
            return Err(BackendError::InventoryFull);
        }
        let avail = self.ledger.balance(buyer_id).available;
        if avail < listing.total_price {
            return Err(BackendError::InsufficientFunds {
                available: avail,
                required: listing.total_price,
            });
        }

        // Commit atomically: mark Sold -> settle buyer/seller/fee sink -> deliver item.
        let fee = catalog.market_fee(listing.total_price);
        let net_seller = self.ledger.settle_market_purchase(
            buyer_id,
            listing.seller_id,
            listing.total_price,
            fee,
            operation_id,
            now_ms,
        )?;
        self.marketplace
            .listings
            .get_mut(&listing_id)
            .unwrap()
            .status = ListingStatus::Sold;
        if let Some(inst_id) = listing.instance_id {
            self.inventories
                .get_mut(&buyer_id)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        } else {
            self.inventories.get_mut(&buyer_id).unwrap().add_stack(
                &catalog,
                &listing.item_id,
                listing.quantity,
            )?;
        }

        let tx = MarketTransaction {
            market_tx_id: Uuid128::random_v4()?,
            listing_id,
            buyer_id,
            seller_id: listing.seller_id,
            gross_price: listing.total_price,
            fee_amount: fee,
            net_seller_amount: net_seller,
            operation_id,
            created_at_ms: now_ms,
        };
        self.marketplace.transactions.push(tx.clone());
        self.metrics.market_sales_total += 1;
        self.emit_domain_event(
            operation_id,
            "commerce",
            DomainEvent::MarketSold {
                seller_id: listing.seller_id,
                buyer_id,
                item_id: listing.item_id,
                net_tokens: net_seller,
            },
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{buyer_id}"),
            "market_buy",
            fp,
            &tx,
            now_ms,
        )?;
        Ok(tx)
    }

    /// Cancels or reclaims an expired listing idempotently, returning escrowed items cleanly to seller (`BE009`, `BE012`).
    pub fn market_cancel_or_reclaim(
        &mut self,
        seller_id: CharacterId,
        listing_id: ListingId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<ListingStatus> {
        self.ensure_db_available()?;
        let actor = char_actor(seller_id);
        let fp = fingerprint_payload("market_cancel", &(seller_id, listing_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let listing = self
            .marketplace
            .listings
            .get(&listing_id)
            .ok_or_else(|| BackendError::NotFound("listing not found".into()))?
            .clone();
        if listing.seller_id != seller_id {
            return Err(BackendError::PermissionDenied("not listing seller".into()));
        }
        if !matches!(
            listing.status,
            ListingStatus::Active | ListingStatus::Expired
        ) {
            return Err(BackendError::InvalidState(
                "listing already finalized".into(),
            ));
        }
        let catalog = self.content.active().clone();
        let inventory = self
            .inventories
            .get_mut(&seller_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        if let Some(inst_id) = listing.instance_id {
            inventory.return_instance(&mut self.items, inst_id, listing_id, now_ms)?;
        } else {
            inventory.add_stack(&catalog, &listing.item_id, listing.quantity)?;
        }
        // Both outcomes are terminal: a listing gives its goods back once.
        let final_status = if now_ms >= listing.expires_at_ms {
            ListingStatus::Reclaimed
        } else {
            ListingStatus::Cancelled
        };
        if let Some(listing) = self.marketplace.listings.get_mut(&listing_id) {
            listing.status = final_status;
        }
        self.record_committed_receipt(
            operation_id,
            actor,
            "market_cancel",
            fp,
            &final_status,
            now_ms,
        )?;
        Ok(final_status)
    }
}
