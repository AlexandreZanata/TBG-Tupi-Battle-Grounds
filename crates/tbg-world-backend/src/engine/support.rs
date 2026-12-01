//! Shared domain-local helper primitives for `BackendEngine` submodules.

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::CharacterId;
use crate::items::ItemLocation;

pub(super) const MAIL_REFUND_ACTOR: &str = "system:mail_refund";
pub(super) const TRADE_CANCEL_ACTOR: &str = "system:trade_cancel";

pub(super) fn char_actor(character_id: CharacterId) -> String {
    format!("char:{character_id}")
}

/// Stack paths (sell, list, trade a quantity) take only stackable items;
/// unique instances move by instance id (audit: stack paths minted value).
pub(super) fn stackable_item<'a>(
    catalog: &'a BackendCatalog,
    item_id: &str,
) -> BackendResult<&'a crate::content::ItemDef> {
    let item = catalog
        .items
        .get(item_id)
        .ok_or_else(|| BackendError::NotFound(format!("item {item_id}")))?;
    if !item.stackable {
        return Err(BackendError::InvalidInput(format!(
            "item {item_id} is unique; use its instance"
        )));
    }
    Ok(item)
}

/// The highest item upgrade level (BE013).
pub(super) const MAX_UPGRADE_LEVEL: u8 = 15;

/// Whether an instance sits in its owner's inventory or equipment, not in
/// trade, market or mail escrow.
pub(super) fn held_by(location: &ItemLocation, character_id: CharacterId) -> bool {
    matches!(
        location,
        ItemLocation::Inventory { character_id: owner, .. }
            | ItemLocation::Equipment { character_id: owner, .. } if *owner == character_id
    )
}
