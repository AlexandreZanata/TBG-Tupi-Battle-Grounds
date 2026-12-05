//! ADR-0048 the equipment screen's arithmetic: the outfit's totals now and after a change,
//! through the core's own composition and walking-step functions, and which worn pieces a new
//! piece displaces (every piece whose slots overlap it, the authority's rule).
use crate::appearance::wear::wear_catalog;
use tbg_world_core::{WearModifiers, WornPiece, outfit_totals, walking_step};
use tbg_world_protocol::{OutfitView, WearCard};

/// What the outfit gives on foot: maximum life, defense, walking step and extra bag slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Totals {
    pub max_hp: u32,
    pub defense: u16,
    pub step_cm: i32,
    pub bag: u8,
}

fn worn_piece(card: &WearCard) -> WornPiece {
    WornPiece {
        instance: u128::from_be_bytes(card.instance),
        slot: card.slot,
        visual: 0,
        dye: card.dye,
        modifiers: WearModifiers {
            hp: card.mods.hp,
            defense: card.mods.defense,
            speed_bps: card.mods.speed_bps,
        },
        durability: card.durability,
        max_durability: card.max_durability,
        maintenance: card.repairs,
    }
}

/// The totals of `worn` over the view's base, through the simulation's own functions.
pub(super) fn totals<'a>(view: &OutfitView, worn: impl Iterator<Item = &'a WearCard>) -> Totals {
    let worn: Vec<&WearCard> = worn.collect();
    let pieces: Vec<WornPiece> = worn.iter().map(|card| worn_piece(card)).collect();
    let sum = outfit_totals(&pieces);
    Totals {
        max_hp: u32::from(view.base_hp) + u32::from(sum.hp),
        defense: sum.defense,
        step_cm: walking_step(i32::from(view.base_step_cm), sum.speed_bps),
        bag: worn
            .iter()
            .fold(0, |bag, card| bag.saturating_add(card.mods.bag)),
    }
}

/// Every slot a piece occupies when worn in `slot`.
pub(super) fn occupied(card: &WearCard, slot: u8) -> Vec<u8> {
    wear_catalog()
        .item(&card.item_id)
        .map_or_else(|| vec![slot], |item| item.occupies(slot))
}

/// The worn pieces that stay when `piece` goes into `slot`: the authority returns every piece
/// whose slots overlap the new one's to the bag.
pub(super) fn kept<'a>(
    view: &'a OutfitView,
    piece: &WearCard,
    slot: u8,
) -> impl Iterator<Item = &'a WearCard> {
    let taken = occupied(piece, slot);
    view.worn
        .iter()
        .filter(move |worn| occupied(worn, worn.slot).iter().all(|s| !taken.contains(s)))
}

/// The slot a bag piece goes into: the chosen slot when it fits there, else its first free
/// slot, else its preferred one.
pub(super) fn target_slot(view: &OutfitView, piece: &WearCard, chosen: Option<u8>) -> Option<u8> {
    let slots = wear_catalog().item(&piece.item_id)?.slots();
    if let Some(slot) = chosen.filter(|slot| slots.contains(slot)) {
        return Some(slot);
    }
    let busy = |slot: &u8| {
        view.worn
            .iter()
            .any(|worn| occupied(worn, worn.slot).contains(slot))
    };
    slots
        .iter()
        .copied()
        .find(|slot| !busy(slot))
        .or_else(|| slots.first().copied())
}

/// The bag piece as it would be worn, in the slot it would take. Like the authority, a dyeable
/// piece keeps the dye its slot showed.
pub(super) fn placed(view: &OutfitView, piece: &WearCard, chosen: Option<u8>) -> Option<WearCard> {
    let slot = target_slot(view, piece, chosen)?;
    let dyeable = wear_catalog()
        .item(&piece.item_id)
        .is_some_and(|item| item.wear.dyeable);
    let dye = view
        .worn
        .iter()
        .find(|worn| worn.slot == slot && dyeable)
        .map_or(0, |worn| worn.dye);
    Some(WearCard {
        slot,
        dye,
        ..piece.clone()
    })
}

/// The totals now, and with the chosen bag piece worn (or without the chosen worn piece).
pub(super) fn compare(view: &OutfitView, change: Change) -> (Totals, Option<Totals>) {
    let now = totals(view, view.worn.iter());
    let after = match change {
        Change::None => None,
        Change::Wear(piece, chosen) => placed(view, piece, chosen).map(|placed| {
            totals(
                view,
                kept(view, &placed, placed.slot).chain(std::iter::once(&placed)),
            )
        }),
        Change::Remove(slot) => Some(totals(view, view.worn.iter().filter(|w| w.slot != slot))),
    };
    (now, after)
}

/// A change under consideration.
#[derive(Clone, Copy)]
pub(super) enum Change<'a> {
    None,
    Wear(&'a WearCard, Option<u8>),
    Remove(u8),
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::{OutfitResult, WEAR_IN_BAG, WEAR_WORN, WearMods};

    fn card(item: &str, slot: u8, place: u8, mods: WearMods, durability: u16) -> WearCard {
        WearCard {
            instance: [slot + place * 20; 16],
            item_id: item.into(),
            slot,
            place,
            upgrade: 0,
            durability,
            max_durability: 160,
            repairs: 0,
            mods,
            dye: 0,
            bound: false,
            origin: 3,
            maker: "#1".into(),
            made_unix: 0,
        }
    }

    fn mods(hp: i16, defense: i16, speed_bps: i16, bag: u8) -> WearMods {
        WearMods {
            hp,
            defense,
            speed_bps,
            bag,
        }
    }

    #[test]
    fn adr0048_the_comparison_follows_the_authority_rules() {
        let catalog = wear_catalog();
        let coat = catalog.item("herbalist_coat").unwrap();
        let trousers = catalog
            .items
            .iter()
            .find(|i| i.wear.slot == "legs")
            .unwrap();
        let chest = catalog
            .items
            .iter()
            .find(|i| i.wear.slot == "chest" && i.wear.covers.is_empty())
            .unwrap();
        let view = OutfitView {
            epoch: 1,
            revision: 4,
            result: OutfitResult::Ready,
            worn: vec![
                card(&chest.id, 1, WEAR_WORN, mods(6, 6, -75, 0), 160),
                card(&trousers.id, 5, WEAR_WORN, mods(4, 8, -300, 0), 0),
            ],
            bag: vec![card(&coat.id, 1, WEAR_IN_BAG, mods(2, 1, 0, 0), 160)],
            totals: mods(6, 6, -75, 0),
            base_hp: 120,
            base_step_cm: 11,
            step_cm: 11,
            capacity: 60,
        };
        let (now, _) = compare(&view, Change::None);
        // Broken trousers give nothing; the authority's own step for −75 bps.
        assert_eq!(
            (now.max_hp, now.defense, now.step_cm),
            (126, 6, i32::from(view.step_cm))
        );
        // The long coat takes the chest and the legs: both worn pieces come off.
        let (_, after) = compare(&view, Change::Wear(&view.bag[0], None));
        let after = after.unwrap();
        assert_eq!((after.max_hp, after.defense, after.step_cm), (122, 1, 11));
        assert_eq!(kept(&view, &view.bag[0], 1).count(), 0);
        // The dyeable coat keeps the dye the chest slot showed, as the authority writes it.
        let mut dyed = view.clone();
        dyed.worn[0].dye = 5;
        assert_eq!(placed(&dyed, &dyed.bag[0], None).map(|c| c.dye), Some(5));
        let (_, removed) = compare(&view, Change::Remove(1));
        assert_eq!(removed.unwrap().defense, 0);
    }
}
