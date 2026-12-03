//! The healing consumables the explorer carries, each with the bag slot a `Consume` names.
//!
//! ponytail: the field inventory lists stacks in slot order without their slot numbers, so a
//! slot is exact only from a vault view at least as new as the bag, or while the bag has no
//! gaps. A wrong guess is refused by the authority (`NotOwned`/`WrongTarget`) unless an
//! earlier healing stack of the same kind sits there. Carry the slot in `InventoryStack`
//! (a wire change) to make it exact everywhere.

use tbg_world_protocol::{InventoryView, VaultView};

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
pub(in crate::game) fn remedies(
    inventory: Option<&InventoryView>,
    vault: Option<&VaultView>,
) -> Vec<Remedy> {
    let fresh_vault =
        vault.filter(|v| inventory.is_none_or(|bag| v.revision >= bag.carriage_revision));
    let stacks: Vec<(u16, &str, u16)> = match (fresh_vault, inventory) {
        (Some(vault), _) => vault
            .bag
            .iter()
            .map(|row| (row.slot, row.item_id.as_str(), row.quantity))
            .collect(),
        (None, Some(bag)) => bag
            .stacks
            .iter()
            .enumerate()
            .map(|(i, s)| (i as u16, s.item_id.as_str(), s.quantity))
            .collect(),
        (None, None) => Vec::new(),
    };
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
    use tbg_world_protocol::{InventoryStack, VaultResult, VaultSlot};

    fn bag(revision: u64, items: &[(&str, u16)]) -> InventoryView {
        InventoryView {
            carried_count: 0,
            carried_weapons: 0,
            carriage_revision: revision,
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

    fn vault(revision: u64, rows: &[(u16, &str, u16)]) -> VaultView {
        VaultView {
            epoch: 1,
            revision,
            carried_count: 0,
            carried_weapons: 0,
            stored_weapons: 0,
            wallet: 0,
            wallet_revision: 1,
            stored_coins: 0,
            bag: rows
                .iter()
                .map(|(slot, id, q)| VaultSlot {
                    slot: *slot,
                    item_id: (*id).to_owned(),
                    quantity: *q,
                })
                .collect(),
            storage: Vec::new(),
            result: VaultResult::Ready,
            weapons: Vec::new(),
        }
    }

    #[test]
    fn adr0041_only_healing_consumables_are_offered_explorer_first() {
        let carried = bag(
            3,
            &[("wood", 5), ("mount_healing_balm", 2), ("healing_herb", 4)],
        );
        let found = remedies(Some(&carried), None);
        let ids: Vec<(&str, u8, bool)> = found
            .iter()
            .map(|r| (r.item_id.as_str(), r.slot, r.mount))
            .collect();
        assert_eq!(
            ids,
            [("healing_herb", 2, false), ("mount_healing_balm", 1, true)]
        );
        assert_eq!(found[0].amount, 45, "the catalog's heal");
    }

    #[test]
    fn a_vault_view_as_new_as_the_bag_gives_the_exact_slots() {
        let carried = bag(5, &[("wood", 5), ("healing_herb", 4)]);
        let exact = vault(5, &[(0, "wood", 5), (3, "healing_herb", 4)]);
        assert_eq!(remedies(Some(&carried), Some(&exact))[0].slot, 3);
        let stale = vault(4, &[(0, "wood", 5), (3, "healing_herb", 4)]);
        assert_eq!(remedies(Some(&carried), Some(&stale))[0].slot, 1);
    }
}
