//! The healing consumables the explorer carries, each with the position in the field
//! inventory's slot-ordered list that a `Consume` names (ADR-0041); the authority resolves the
//! same position in the same order.

use tbg_world_protocol::InventoryView;

use crate::game::hunter_bag::healing;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::game) struct Remedy {
    pub item_id: String,
    pub quantity: u16,
    pub slot: u8,
    pub amount: u16,
    /// Heals a dinosaur; otherwise the explorer.
    pub mount: bool,
}

/// One entry per healing stack, explorer remedies first, then by slot.
pub(in crate::game) fn remedies(inventory: Option<&InventoryView>) -> Vec<Remedy> {
    let stacks: Vec<(usize, &str, u16)> = inventory
        .map(|bag| {
            bag.stacks
                .iter()
                .enumerate()
                .map(|(i, s)| (i, s.item_id.as_str(), s.quantity))
                .collect()
        })
        .unwrap_or_default();
    let mut found: Vec<Remedy> = stacks
        .into_iter()
        .filter(|(_, _, quantity)| *quantity > 0)
        .filter_map(|(slot, item, quantity)| {
            let (amount, mount) = healing(item)?;
            Some(Remedy {
                item_id: item.to_owned(),
                quantity,
                slot: u8::try_from(slot).ok()?,
                amount,
                mount,
            })
        })
        .collect();
    found.sort_by_key(|r| (r.mount, r.slot));
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::InventoryStack;

    fn bag(items: &[(&str, u16)]) -> InventoryView {
        InventoryView {
            carried_count: 0,
            carried_weapons: 0,
            carriage_revision: 1,
            capacity: 20,
            used_slots: items.len() as u16,
            stacks: items
                .iter()
                .map(|(id, q)| InventoryStack {
                    item_id: (*id).to_owned(),
                    quantity: *q,
                })
                .collect(),
        }
    }

    #[test]
    fn adr0041_only_healing_consumables_are_offered_explorer_first() {
        let carried = bag(&[("wood", 5), ("mount_healing_balm", 2), ("healing_herb", 4)]);
        let found = remedies(Some(&carried));
        let ids: Vec<(&str, u8, bool)> = found
            .iter()
            .map(|r| (r.item_id.as_str(), r.slot, r.mount))
            .collect();
        assert_eq!(
            ids,
            [("healing_herb", 2, false), ("mount_healing_balm", 1, true)],
            "positions in the listed order"
        );
        assert_eq!(found[0].amount, 45, "the catalog's heal");
    }
}
