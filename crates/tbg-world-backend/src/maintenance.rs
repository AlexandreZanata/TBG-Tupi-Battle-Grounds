//! Bounded in-memory state (security audit): caps checked inline by the
//! commerce paths, and a periodic sweep that expires open escrow and drops
//! settled records past their retention, so no request grows memory forever.

use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, TimestampMs};
use crate::marketplace::ListingStatus;
use crate::trade::TradeState;
use crate::transactions::IDEMPOTENCY_RETENTION_MS;

/// Open trades (not yet settled or closed) one character may hold.
pub const MAX_OPEN_TRADES_PER_CHARACTER: usize = 3;
/// Listings one seller may have waiting for a buyer or a reclaim.
pub const MAX_OPEN_LISTINGS_PER_SELLER: usize = 50;
/// The longest a listing may stay up.
pub const MAX_LISTING_TTL_MS: u64 = 7 * 24 * 60 * 60 * 1_000;
/// Settled trades, listings, mail, receipts and processed events are kept
/// this long for replays and support, then dropped from memory (compacted
/// receipts advance each actor's watermark so expired ids never replay).
pub const RECORD_RETENTION_MS: u64 = IDEMPOTENCY_RETENTION_MS;
/// The in-memory audit and crafting mirrors keep at most this many entries.
pub const MAX_IN_MEMORY_LOG: usize = 10_000;
const MAINTENANCE_INTERVAL_MS: u64 = 60_000;

impl BackendEngine {
    pub(crate) fn ensure_trade_room(&self, character_id: CharacterId) -> BackendResult<()> {
        let open = self
            .trades
            .values()
            .filter(|trade| trade.is_participant(character_id) && !closed(trade.state))
            .count();
        if open >= MAX_OPEN_TRADES_PER_CHARACTER {
            return Err(BackendError::RateLimited("too many open trades".into()));
        }
        Ok(())
    }

    pub(crate) fn ensure_listing_room(
        &self,
        seller_id: CharacterId,
        ttl_ms: u64,
    ) -> BackendResult<()> {
        if ttl_ms > MAX_LISTING_TTL_MS {
            return Err(BackendError::InvalidInput(
                "listing lifetime too long".into(),
            ));
        }
        let open = self
            .marketplace
            .listings
            .values()
            .filter(|listing| {
                listing.seller_id == seller_id
                    && matches!(
                        listing.status,
                        ListingStatus::Active | ListingStatus::Expired
                    )
            })
            .count();
        if open >= MAX_OPEN_LISTINGS_PER_SELLER {
            return Err(BackendError::RateLimited("too many open listings".into()));
        }
        Ok(())
    }

    /// Run the sweep at most once per interval (called from commerce paths).
    pub(crate) fn maybe_maintain(&mut self, now_ms: TimestampMs) {
        if now_ms.saturating_sub(self.last_maintenance_ms) >= MAINTENANCE_INTERVAL_MS {
            self.run_maintenance(now_ms);
        }
    }

    /// Expire overdue trades (returning their escrow) and listings, then drop
    /// settled records older than the retention.
    pub fn run_maintenance(&mut self, now_ms: TimestampMs) {
        self.last_observed_ms = self.last_observed_ms.max(now_ms);
        self.last_maintenance_ms = now_ms;
        let overdue: Vec<_> = self
            .trades
            .iter()
            .filter(|(_, trade)| now_ms >= trade.expires_at_ms && !closed(trade.state))
            .map(|(id, _)| *id)
            .collect();
        for trade_id in overdue {
            // A trade that cannot return its escrow now stays and is retried.
            let _ = self.cancel_trade_internal(trade_id, true, now_ms);
        }
        for listing in self.marketplace.listings.values_mut() {
            if listing.status == ListingStatus::Active && now_ms >= listing.expires_at_ms {
                listing.status = ListingStatus::Expired;
            }
        }
        let cutoff = now_ms.saturating_sub(RECORD_RETENTION_MS);
        self.trades
            .retain(|_, trade| !(closed(trade.state) && trade.expires_at_ms < cutoff));
        self.marketplace.listings.retain(|_, listing| {
            !(matches!(
                listing.status,
                ListingStatus::Sold | ListingStatus::Cancelled | ListingStatus::Reclaimed
            ) && listing.expires_at_ms < cutoff)
        });
        self.social.mails.retain(|_, mail| {
            let settled = mail.claimed_at_ms.or(mail.refunded_at_ms);
            !settled.is_some_and(|at| at < cutoff)
        });
        self.receipts.compact_before(cutoff);
        self.outbox.prune_processed(cutoff);
        trim_front(&mut self.crafting_receipts);
        trim_front(&mut self.admin_audit);
        trim_front(&mut self.marketplace.transactions);
    }
}

fn closed(state: TradeState) -> bool {
    matches!(
        state,
        TradeState::Completed | TradeState::Cancelled | TradeState::Expired
    )
}

/// Keep the newest `MAX_IN_MEMORY_LOG` entries.
fn trim_front<T>(log: &mut Vec<T>) {
    let excess = log.len().saturating_sub(MAX_IN_MEMORY_LOG);
    if excess > 0 {
        log.drain(..excess);
    }
}
