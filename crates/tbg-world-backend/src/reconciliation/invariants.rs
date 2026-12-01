//! Conservation and single-occupancy invariant verifiers for stacks and unique instances (`BE002`, `BE003`).

use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId};
use crate::items::ItemLocation;

use super::{ContainerScan, FoundInstances, StackSupply};

pub(super) fn check_reserved_stacks(scan: &ContainerScan) -> BackendResult<u64> {
    if scan.actual_reserved_stacks != scan.expected_reserved_stacks {
        return Err(BackendError::EconomyInvariantViolation(format!(
            "reserved stack mismatch: inventory={:?}, open_trades={:?}",
            scan.actual_reserved_stacks, scan.expected_reserved_stacks
        )));
    }
    Ok(scan.actual_reserved_stacks.values().copied().sum())
}

pub(super) fn check_stackable_conservation(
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

pub(super) fn check_unique_instances(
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

pub(super) fn record_instance(
    found: &mut FoundInstances,
    id: ItemInstanceId,
    location: ItemLocation,
    item_id: Option<String>,
) {
    found.entry(id).or_default().push((location, item_id));
}
