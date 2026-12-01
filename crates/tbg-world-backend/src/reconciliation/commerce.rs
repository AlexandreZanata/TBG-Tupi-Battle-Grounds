//! Reconciliation scanners for open trades, marketplace listings, and unsettled mail (`BE008`, `BE009`, `BE010`).

use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::items::ItemLocation;
use crate::marketplace::ListingStatus;

use super::ContainerScan;
use super::invariants::record_instance;

pub(super) fn scan_trades(engine: &BackendEngine, scan: &mut ContainerScan) -> BackendResult<()> {
    let catalog = engine.catalog();
    for trade in engine.trades.values() {
        if trade.is_terminal() {
            continue;
        }
        for (owner, offer) in [
            (trade.char_a, &trade.offer_a),
            (trade.char_b, &trade.offer_b),
        ] {
            for (item_id, &qty) in &offer.stack_items {
                let def = catalog.items.get(item_id).ok_or_else(|| {
                    BackendError::EconomyInvariantViolation(format!(
                        "orphan stack item {item_id} in trade {}",
                        trade.trade_id.to_hyphenated()
                    ))
                })?;
                if !def.stackable || qty == 0 {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "invalid stack offer ({item_id}, {qty}) in trade {}",
                        trade.trade_id.to_hyphenated()
                    )));
                }
                *scan
                    .expected_reserved_stacks
                    .entry((owner, item_id.clone()))
                    .or_insert(0) += u64::from(qty);
            }
            for &id in &offer.unique_instances {
                record_instance(
                    &mut scan.found_instances,
                    id,
                    ItemLocation::TradeEscrow {
                        trade_id: trade.trade_id,
                        owner_id: owner,
                    },
                    None,
                );
            }
        }
    }
    Ok(())
}

pub(super) fn scan_marketplace(
    engine: &BackendEngine,
    scan: &mut ContainerScan,
) -> BackendResult<()> {
    let catalog = engine.catalog();
    for listing in engine.marketplace.listings.values() {
        if !matches!(
            listing.status,
            ListingStatus::Active | ListingStatus::Expired
        ) {
            continue;
        }
        let def = catalog.items.get(&listing.item_id).ok_or_else(|| {
            BackendError::EconomyInvariantViolation(format!(
                "orphan market listing item {}",
                listing.item_id
            ))
        })?;
        if listing.total_price <= 0 {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "non-positive listing price on {}",
                listing.listing_id.to_hyphenated()
            )));
        }
        if def.stackable {
            if listing.instance_id.is_some() || listing.quantity == 0 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "invalid stack listing {}",
                    listing.listing_id.to_hyphenated()
                )));
            }
            *scan
                .physical_stacks
                .entry(listing.item_id.clone())
                .or_insert(0) += u64::from(listing.quantity);
        } else {
            let Some(id) = listing.instance_id else {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "unique listing {} missing instance_id",
                    listing.listing_id.to_hyphenated()
                )));
            };
            if listing.quantity != 1 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "unique listing {} has quantity {}",
                    listing.listing_id.to_hyphenated(),
                    listing.quantity
                )));
            }
            record_instance(
                &mut scan.found_instances,
                id,
                ItemLocation::MarketEscrow {
                    listing_id: listing.listing_id,
                    seller_id: listing.seller_id,
                },
                Some(listing.item_id.clone()),
            );
        }
    }
    Ok(())
}

pub(super) fn scan_mail(engine: &BackendEngine, scan: &mut ContainerScan) -> BackendResult<()> {
    for mail in engine.social.mails.values() {
        if mail.claimed_at_ms.is_some() || mail.refunded_at_ms.is_some() {
            continue;
        }
        if mail.attached_tokens < 0 {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "negative mail tokens on {}",
                mail.mail_id.to_hyphenated()
            )));
        }
        if let Some(id) = mail.attached_instance_id {
            if mail.attached_qty != 1 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "mail {} with instance attachment has qty {}",
                    mail.mail_id.to_hyphenated(),
                    mail.attached_qty
                )));
            }
            record_instance(
                &mut scan.found_instances,
                id,
                ItemLocation::MailEscrow {
                    mail_id: mail.mail_id,
                    sender_id: mail.sender_id,
                },
                mail.attached_item_id.clone(),
            );
        } else if mail.attached_qty != 0 {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "mail {} carries stack qty {} without an instance",
                mail.mail_id.to_hyphenated(),
                mail.attached_qty
            )));
        }
    }
    Ok(())
}
