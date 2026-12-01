//! Reconciliation scanners for inventories, pending reward boxes, personal storage, and equipment (`BE003`, `BE004`).

use std::collections::BTreeSet;

use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, Uuid128};
use crate::items::ItemLocation;

use super::ContainerScan;
use super::invariants::record_instance;

pub(super) fn scan_inventories_and_pending(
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

pub(super) fn scan_storages(engine: &BackendEngine, scan: &mut ContainerScan) -> BackendResult<()> {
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

pub(super) fn scan_equipment(engine: &BackendEngine, scan: &mut ContainerScan) {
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
