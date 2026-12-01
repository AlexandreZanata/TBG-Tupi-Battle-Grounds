//! End-to-end economy reconciliation across wallet ledger, stackable conservation,
//! trade reservations, inventory/storage/pending/market containers, and unique instance locations.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId, Uuid128};
use crate::items::ItemLocation;
use crate::ledger::LedgerAuditReport;
use crate::marketplace::ListingStatus;

/// Full reconciliation report asserting zero ledger drift, stackable conservation,
/// matching trade reservations, valid containers, and single consistent unique locations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EconomyReconciliation {
    pub ledger: LedgerAuditReport,
    pub unique_instances_checked: usize,
    pub total_trade_reserved_tokens: i64,
    pub total_trade_reserved_stacks: u64,
    pub stackable_items_checked: usize,
}

type FoundInstances = BTreeMap<ItemInstanceId, Vec<(ItemLocation, Option<String>)>>;
type StackSupply = BTreeMap<String, u64>;
type ReservedStacks = BTreeMap<(CharacterId, String), u64>;

#[derive(Default)]
struct ContainerScan {
    physical_stacks: StackSupply,
    actual_reserved_stacks: ReservedStacks,
    expected_reserved_stacks: ReservedStacks,
    found_instances: FoundInstances,
}

pub(crate) fn reconcile_engine(engine: &BackendEngine) -> BackendResult<EconomyReconciliation> {
    let mail_escrow = engine.social.total_unclaimed_mail_tokens();
    let ledger = engine.ledger.reconcile(mail_escrow)?;
    let total_trade_reserved_tokens = check_trade_reserved_tokens(engine)?;

    let mut scan = ContainerScan::default();
    scan_inventories_and_pending(engine, &mut scan)?;
    scan_storages(engine, &mut scan)?;
    scan_equipment(engine, &mut scan);
    scan_trades(engine, &mut scan)?;
    scan_marketplace(engine, &mut scan)?;
    scan_mail(engine, &mut scan)?;

    let total_trade_reserved_stacks = check_reserved_stacks(&scan)?;
    let stackable_items_checked = check_stackable_conservation(engine, &scan.physical_stacks)?;
    let unique_instances_checked = check_unique_instances(engine, &scan.found_instances)?;

    Ok(EconomyReconciliation {
        ledger,
        unique_instances_checked,
        total_trade_reserved_tokens,
        total_trade_reserved_stacks,
        stackable_items_checked,
    })
}

fn check_trade_reserved_tokens(engine: &BackendEngine) -> BackendResult<i64> {
    let mut expected_reserved: BTreeMap<CharacterId, i64> = BTreeMap::new();
    for trade in engine.trades.values() {
        if !trade.is_terminal() {
            *expected_reserved.entry(trade.char_a).or_insert(0) += trade.offer_a.tokens;
            *expected_reserved.entry(trade.char_b).or_insert(0) += trade.offer_b.tokens;
        }
    }
    let mut total_trade_reserved = 0i64;
    for &cid in engine.characters.keys() {
        let expected = expected_reserved.get(&cid).copied().unwrap_or(0);
        let actual = engine.ledger.balance(cid).reserved;
        if actual != expected {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "character {cid} reserved mismatch: wallet={actual}, active_trades={expected}"
            )));
        }
        total_trade_reserved += actual;
    }
    for (&cid, &expected) in &expected_reserved {
        if expected > 0 && !engine.characters.contains_key(&cid) {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "active trade reserves {expected} tokens for unknown character {cid}"
            )));
        }
    }
    Ok(total_trade_reserved)
}

fn scan_inventories_and_pending(
    engine: &BackendEngine,
    scan: &mut ContainerScan,
) -> BackendResult<()> {
    let catalog = engine.catalog();
    for (&cid, inv) in &engine.inventories {
        if inv.character_id != cid
            || inv.capacity > inv.max_capacity
            || inv.slots.len() > inv.capacity
        {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "inventory capacity invariant violated on char {cid}"
            )));
        }
        for (&slot_idx, slot) in &inv.slots {
            if slot_idx >= inv.capacity {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "inventory slot {slot_idx} out of bounds on char {cid}"
                )));
            }
            let def = catalog.items.get(&slot.item_id).ok_or_else(|| {
                BackendError::EconomyInvariantViolation(format!("orphan item {}", slot.item_id))
            })?;
            if def.stackable {
                if slot.instance_id.is_some()
                    || slot.quantity == 0
                    || slot.quantity > def.max_stack
                    || slot.reserved_qty > slot.quantity
                {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "invalid stack slot on char {cid}: {slot:?}"
                    )));
                }
                *scan
                    .physical_stacks
                    .entry(slot.item_id.clone())
                    .or_insert(0) += u64::from(slot.quantity);
                if slot.reserved_qty > 0 {
                    *scan
                        .actual_reserved_stacks
                        .entry((cid, slot.item_id.clone()))
                        .or_insert(0) += u64::from(slot.reserved_qty);
                }
            } else {
                let Some(id) = slot.instance_id else {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "unique item {} missing instance_id in inventory of char {cid}",
                        slot.item_id
                    )));
                };
                if slot.quantity != 1 || slot.reserved_qty != 0 {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "invalid unique inventory slot on char {cid}: {slot:?}"
                    )));
                }
                record_instance(
                    &mut scan.found_instances,
                    id,
                    ItemLocation::Inventory {
                        character_id: cid,
                        slot: slot_idx,
                    },
                    Some(slot.item_id.clone()),
                );
            }
        }
        scan_pending_box(catalog, cid, inv, scan)?;
    }
    Ok(())
}

fn scan_pending_box(
    catalog: &crate::content::BackendCatalog,
    cid: CharacterId,
    inv: &crate::inventory::CharacterInventory,
    scan: &mut ContainerScan,
) -> BackendResult<()> {
    if inv.pending_rewards.len() > inv.max_pending_rewards {
        return Err(BackendError::EconomyInvariantViolation(format!(
            "pending reward box overflow on char {cid}: {} > {}",
            inv.pending_rewards.len(),
            inv.max_pending_rewards
        )));
    }
    let mut seen_reward_ids: BTreeSet<Uuid128> = BTreeSet::new();
    for pr in &inv.pending_rewards {
        if !seen_reward_ids.insert(pr.reward_id) {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "duplicate pending reward_id {} on char {cid}",
                pr.reward_id.to_hyphenated()
            )));
        }
        let def = catalog.items.get(&pr.item_id).ok_or_else(|| {
            BackendError::EconomyInvariantViolation(format!(
                "orphan pending reward item {} on char {cid}",
                pr.item_id
            ))
        })?;
        if def.stackable {
            if pr.instance_id.is_some() || pr.quantity == 0 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "invalid stack pending reward on char {cid}: {pr:?}"
                )));
            }
            *scan.physical_stacks.entry(pr.item_id.clone()).or_insert(0) += u64::from(pr.quantity);
        } else {
            let Some(id) = pr.instance_id else {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "unique pending reward {} missing instance_id on char {cid}",
                    pr.item_id
                )));
            };
            if pr.quantity != 1 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "unique pending reward on char {cid} has quantity {}",
                    pr.quantity
                )));
            }
            record_instance(
                &mut scan.found_instances,
                id,
                ItemLocation::PendingReward {
                    character_id: cid,
                    reward_id: pr.reward_id,
                },
                Some(pr.item_id.clone()),
            );
        }
    }
    Ok(())
}

fn scan_storages(engine: &BackendEngine, scan: &mut ContainerScan) -> BackendResult<()> {
    let catalog = engine.catalog();
    for (&cid, st) in &engine.storages {
        if st.character_id != cid || st.slots.len() > st.capacity {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "storage capacity invariant violated on char {cid}"
            )));
        }
        for (&slot_idx, slot) in &st.slots {
            if slot_idx >= st.capacity || slot.reserved_qty != 0 {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "invalid storage slot {slot_idx} on char {cid}: {slot:?}"
                )));
            }
            let def = catalog.items.get(&slot.item_id).ok_or_else(|| {
                BackendError::EconomyInvariantViolation(format!(
                    "orphan storage item {} on char {cid}",
                    slot.item_id
                ))
            })?;
            if def.stackable {
                if slot.instance_id.is_some() || slot.quantity == 0 || slot.quantity > def.max_stack
                {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "invalid storage stack on char {cid}: {slot:?}"
                    )));
                }
                *scan
                    .physical_stacks
                    .entry(slot.item_id.clone())
                    .or_insert(0) += u64::from(slot.quantity);
            } else {
                let Some(id) = slot.instance_id else {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "unique storage item {} missing instance_id on char {cid}",
                        slot.item_id
                    )));
                };
                if slot.quantity != 1 {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "unique storage slot on char {cid} has quantity {}",
                        slot.quantity
                    )));
                }
                record_instance(
                    &mut scan.found_instances,
                    id,
                    ItemLocation::Storage {
                        character_id: cid,
                        slot: slot_idx,
                    },
                    Some(slot.item_id.clone()),
                );
            }
        }
    }
    Ok(())
}

fn scan_equipment(engine: &BackendEngine, scan: &mut ContainerScan) {
    for (&cid, equip) in &engine.equipment {
        for (&slot, &id) in &equip.slots {
            record_instance(
                &mut scan.found_instances,
                id,
                ItemLocation::Equipment {
                    character_id: cid,
                    slot,
                },
                None,
            );
        }
    }
}

fn scan_trades(engine: &BackendEngine, scan: &mut ContainerScan) -> BackendResult<()> {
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

fn scan_marketplace(engine: &BackendEngine, scan: &mut ContainerScan) -> BackendResult<()> {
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

fn scan_mail(engine: &BackendEngine, scan: &mut ContainerScan) -> BackendResult<()> {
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

fn check_reserved_stacks(scan: &ContainerScan) -> BackendResult<u64> {
    if scan.actual_reserved_stacks != scan.expected_reserved_stacks {
        return Err(BackendError::EconomyInvariantViolation(format!(
            "reserved stack mismatch: inventory={:?}, open_trades={:?}",
            scan.actual_reserved_stacks, scan.expected_reserved_stacks
        )));
    }
    Ok(scan.actual_reserved_stacks.values().copied().sum())
}

fn check_stackable_conservation(
    engine: &BackendEngine,
    physical_stacks: &StackSupply,
) -> BackendResult<usize> {
    let expected_stacks = engine.items.expected_stack_supply()?;
    if *physical_stacks != expected_stacks {
        return Err(BackendError::EconomyInvariantViolation(format!(
            "stackable item conservation mismatch: physical={physical_stacks:?}, ledger={expected_stacks:?}"
        )));
    }
    Ok(physical_stacks.len())
}

fn check_unique_instances(
    engine: &BackendEngine,
    found_instances: &FoundInstances,
) -> BackendResult<usize> {
    let catalog = engine.catalog();
    for &id in found_instances.keys() {
        if engine.items.get(id).is_none() {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "container references unknown unique instance {}",
                id.to_hyphenated()
            )));
        }
    }

    let mut checked = 0usize;
    for inst in engine.items.all_instances() {
        checked += 1;
        let def = catalog.items.get(&inst.item_id).ok_or_else(|| {
            BackendError::EconomyInvariantViolation(format!(
                "unique instance {} references unknown item {}",
                inst.instance_id.to_hyphenated(),
                inst.item_id
            ))
        })?;
        if def.stackable || inst.durability > inst.max_durability {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "unique instance {} violates item definition bounds",
                inst.instance_id.to_hyphenated()
            )));
        }
        let found = found_instances
            .get(&inst.instance_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if inst.location == ItemLocation::Destroyed {
            if !found.is_empty() {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "destroyed instance {} still appears in {found:?}",
                    inst.instance_id.to_hyphenated()
                )));
            }
            continue;
        }
        if found.len() != 1 {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "unique instance {} location={:?} expected 1 occurrence, found {}",
                inst.instance_id.to_hyphenated(),
                inst.location,
                found.len()
            )));
        }
        let (actual_location, container_item_id) = &found[0];
        if actual_location != &inst.location {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "unique instance {} location drift: store={:?}, container={:?}",
                inst.instance_id.to_hyphenated(),
                inst.location,
                actual_location
            )));
        }
        if let Some(cid_item) = container_item_id
            && cid_item != &inst.item_id
        {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "unique instance {} item_id drift: store={}, container={cid_item}",
                inst.instance_id.to_hyphenated(),
                inst.item_id
            )));
        }
        let expected_owner = expected_owner_for_location(&inst.location);
        if inst.owner_character_id != expected_owner {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "unique instance {} owner drift: store={:?}, location_owner={expected_owner:?}",
                inst.instance_id.to_hyphenated(),
                inst.owner_character_id
            )));
        }
        if inst.bound
            && matches!(
                inst.location,
                ItemLocation::TradeEscrow { .. }
                    | ItemLocation::MarketEscrow { .. }
                    | ItemLocation::MailEscrow { .. }
            )
        {
            return Err(BackendError::EconomyInvariantViolation(format!(
                "bound instance {} found in forbidden escrow {:?}",
                inst.instance_id.to_hyphenated(),
                inst.location
            )));
        }
    }
    Ok(checked)
}

fn expected_owner_for_location(location: &ItemLocation) -> Option<CharacterId> {
    match *location {
        ItemLocation::Inventory { character_id, .. }
        | ItemLocation::Equipment { character_id, .. }
        | ItemLocation::Storage { character_id, .. }
        | ItemLocation::PendingReward { character_id, .. } => Some(character_id),
        ItemLocation::TradeEscrow { owner_id, .. } => Some(owner_id),
        ItemLocation::MarketEscrow { seller_id, .. } => Some(seller_id),
        ItemLocation::MailEscrow { sender_id, .. } => Some(sender_id),
        ItemLocation::Destroyed => None,
    }
}

fn record_instance(
    found: &mut FoundInstances,
    id: ItemInstanceId,
    location: ItemLocation,
    item_id: Option<String>,
) {
    found.entry(id).or_default().push((location, item_id));
}
