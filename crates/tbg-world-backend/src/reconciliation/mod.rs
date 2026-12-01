//! Full-domain economic and item-occupancy reconciliation coordinator (`BE002`, `BE003`, `BE005`).

mod commerce;
mod containers;
mod invariants;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId};
use crate::items::ItemLocation;
use crate::ledger::LedgerAuditReport;

use commerce::{scan_mail, scan_marketplace, scan_trades};
use containers::{scan_equipment, scan_inventories_and_pending, scan_storages};
use invariants::{check_reserved_stacks, check_stackable_conservation, check_unique_instances};

/// matching trade reservations, valid containers, and single consistent unique locations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EconomyReconciliation {
    pub ledger: LedgerAuditReport,
    pub unique_instances_checked: usize,
    pub total_trade_reserved_tokens: i64,
    pub total_trade_reserved_stacks: u64,
    pub stackable_items_checked: usize,
}

pub(super) type FoundInstances = BTreeMap<ItemInstanceId, Vec<(ItemLocation, Option<String>)>>;
pub(super) type StackSupply = BTreeMap<String, u64>;
pub(super) type ReservedStacks = BTreeMap<(CharacterId, String), u64>;

#[derive(Default)]
pub(super) struct ContainerScan {
    physical_stacks: StackSupply,
    pub(super) actual_reserved_stacks: ReservedStacks,
    pub(super) expected_reserved_stacks: ReservedStacks,
    pub(super) found_instances: FoundInstances,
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
