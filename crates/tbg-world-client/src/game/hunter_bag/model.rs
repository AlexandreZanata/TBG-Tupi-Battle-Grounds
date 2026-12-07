//! Project only owned stacks into the inventory, keeping the unlocked loadout and reference pages separate.

use super::{
    HunterBagState, Locale,
    catalog::{self, ITEMS, RECIPES, tr},
};
use crate::game::{
    GameFrame,
    chronicles::catalog::catalog as quests,
    i18n,
    mount_profile::{HUNTER_BAGS, WEAPONS},
};

pub(super) const PAGE: usize = 15;
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub(in crate::game) enum Tab {
    #[default]
    Inventory,
    Equipment,
    Crafting,
    Quests,
}
impl Tab {
    pub(super) const ALL: [Self; 4] = [
        Self::Inventory,
        Self::Equipment,
        Self::Crafting,
        Self::Quests,
    ];
    pub(super) fn label(self, l: Locale) -> &'static str {
        match self {
            Self::Inventory => tr(l, "Inventário", "Inventory"),
            Self::Equipment => tr(l, "Equipamento", "Equipment"),
            Self::Crafting => tr(l, "Criação", "Crafting"),
            Self::Quests => tr(l, "Missões", "Quests"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Sort {
    #[default]
    Catalog,
    Name,
    Quantity,
}
impl Sort {
    pub(super) fn next(self) -> Self {
        match self {
            Self::Catalog => Self::Name,
            Self::Name => Self::Quantity,
            Self::Quantity => Self::Catalog,
        }
    }
    pub(super) fn label(self, l: Locale) -> &'static str {
        match self {
            Self::Catalog => tr(l, "Organizar", "Sort"),
            Self::Name => tr(l, "Nome ↑", "Name ↑"),
            Self::Quantity => tr(l, "Qtd. ↓", "Qty. ↓"),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Entry {
    Material(String, u16, usize),
    Weapon(u8),
    /// ECO04: the carried instance at a belt position, and its model.
    Armed(u8, u8),
    Bag(u8),
    Recipe(usize),
    Quest(usize),
}
impl Entry {
    pub(super) fn icon(&self) -> &'static str {
        match self {
            Self::Material(id, _, _) => catalog::icon(id),
            Self::Weapon(w) | Self::Armed(_, w) => WEAPONS[usize::from(*w)].icon_path,
            Self::Bag(b) => HUNTER_BAGS[usize::from(*b)].icon_path,
            Self::Recipe(i) => catalog::icon(&RECIPES[*i].output_item_id),
            Self::Quest(_) => "ui/field-kit/quest.png",
        }
    }
    pub(super) fn title(&self, l: Locale) -> &str {
        match self {
            Self::Material(id, _, _) => catalog::item_title(l, id),
            Self::Weapon(w) | Self::Armed(_, w) => i18n::weapon_name(l, *w),
            Self::Bag(b) => i18n::bag_name(l, *b),
            Self::Recipe(i) => catalog::recipe_title(l, &RECIPES[*i]),
            Self::Quest(i) => catalog::quest_title(l, &quests().quests[*i]),
        }
    }
    pub(super) fn weapon(&self) -> Option<u8> {
        match self {
            Self::Weapon(w) | Self::Armed(_, w) => Some(*w),
            Self::Material(id, _, _) => WEAPONS.iter().find(|w| w.asset_id == id).map(|w| w.id),
            _ => None,
        }
    }
    pub(super) fn count(&self) -> u16 {
        if let Self::Material(_, qty, _) = self {
            *qty
        } else {
            0
        }
    }
    pub(super) fn same_item(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Material(a, _, slot), Self::Material(b, _, other)) => a == b && slot == other,
            _ => self == other,
        }
    }
}

pub(super) fn carried(
    frame: &GameFrame,
) -> impl Iterator<Item = &'static crate::game::mount_profile::WeaponVisualProfile> {
    let mask = frame
        .inventory
        .as_ref()
        .map_or(0, |bag| bag.carried_weapons);
    WEAPONS
        .iter()
        .filter(move |weapon| mask & (1 << weapon.id) != 0)
}

pub(super) enum FieldSlot<'a> {
    Weapon(&'static crate::game::mount_profile::WeaponVisualProfile),
    Item(&'a str),
    /// ECO04: one carried weapon instance at its belt position.
    Armed(u8, &'a tbg_world_protocol::WeaponCard),
}

/// The belt's armed card, when the authority admitted weapons as instances.
pub(super) fn armed(frame: &GameFrame) -> Option<&tbg_world_protocol::WeaponCard> {
    let belt = frame.arsenal.as_deref()?;
    belt.weapons.get(usize::from(belt.armed))
}

pub(super) fn field_slots(frame: &GameFrame) -> Vec<FieldSlot<'_>> {
    if let Some(belt) = frame.arsenal.as_deref() {
        return belt
            .weapons
            .iter()
            .enumerate()
            .map(|(i, card)| FieldSlot::Armed(i as u8, card))
            .collect();
    }
    let Some(bag) = &frame.inventory else {
        return Vec::new();
    };
    let mut slots: Vec<_> = carried(frame).map(FieldSlot::Weapon).collect();
    let limit = usize::from(bag.carried_count.min(2));
    for item in bag
        .stacks
        .iter()
        .filter(|s| read_item(&s.item_id).is_some_and(|i| i.category == "Weapon"))
    {
        if slots.len() >= limit {
            break;
        }
        if !WEAPONS.iter().any(|w| w.asset_id == item.item_id) {
            slots.push(FieldSlot::Item(&item.item_id));
        }
    }
    for item in &bag.stacks {
        if slots.len() >= limit {
            break;
        }
        if let Some(w) = WEAPONS.iter().find(|w| w.asset_id == item.item_id) {
            slots.push(FieldSlot::Weapon(w));
        }
    }
    slots
}

pub(super) fn contents(frame: &GameFrame, state: &HunterBagState, l: Locale) -> Vec<Entry> {
    match state.tab {
        Tab::Inventory => {
            let mut rows: Vec<_> = frame
                .inventory
                .iter()
                .flat_map(|view| view.stacks.iter())
                .enumerate()
                .filter(|(_, s)| s.quantity > 0)
                .map(|(slot, s)| Entry::Material(s.item_id.clone(), s.quantity, slot))
                .collect();
            match state.sort {
                Sort::Name => rows.sort_by(|a, b| a.title(l).cmp(b.title(l))),
                Sort::Quantity => rows.sort_by(|a, b| {
                    b.count()
                        .cmp(&a.count())
                        .then_with(|| a.title(l).cmp(b.title(l)))
                }),
                Sort::Catalog => {}
            }
            rows
        }
        Tab::Equipment => {
            // ECO04: each carried instance is its own entry, even two of one model.
            let weapons: Vec<Entry> = match frame.arsenal.as_deref() {
                Some(belt) => belt
                    .weapons
                    .iter()
                    .enumerate()
                    .map(|(i, c)| Entry::Armed(i as u8, c.weapon_id))
                    .collect(),
                None => carried(frame).map(|w| Entry::Weapon(w.id)).collect(),
            };
            weapons
                .into_iter()
                .chain(HUNTER_BAGS.iter().map(|b| Entry::Bag(b.id)))
                .collect()
        }
        Tab::Crafting => (0..RECIPES.len()).map(Entry::Recipe).collect(),
        Tab::Quests => (0..quests().quests.len()).map(Entry::Quest).collect(),
    }
}
pub(super) fn pages(frame: &GameFrame, tab: Tab, entries: usize) -> usize {
    let visible = if tab == Tab::Inventory {
        entries.max(
            frame
                .inventory
                .as_ref()
                .map_or(0, |v| usize::from(v.capacity)),
        )
    } else {
        entries
    };
    visible.div_ceil(PAGE).max(1)
}
pub(super) fn read_item(id: &str) -> Option<&'static catalog::Item> {
    ITEMS.iter().find(|i| i.id == id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_width_buttons_fit_their_label_in_every_locale() {
        // Tabs are 102–113 px wide and the sort button 72 px, at an 11 px font.
        for locale in [Locale::PtBr, Locale::EnUs] {
            for tab in Tab::ALL {
                assert!(tab.label(locale).chars().count() <= 13, "{tab:?}");
            }
            for sort in [Sort::Catalog, Sort::Name, Sort::Quantity] {
                assert!(sort.label(locale).chars().count() <= 10, "{sort:?}");
            }
        }
    }
    #[test]
    fn quantities_and_localized_order_are_distinct() {
        let row = Entry::Material("plant_fiber".to_owned(), 7, 0);
        assert_eq!(row.count(), 7);
        assert_eq!(row.title(Locale::PtBr), "Fibra vegetal");
        assert!(row.same_item(&Entry::Material("plant_fiber".into(), 9, 0)));
        assert!(!row.same_item(&Entry::Material("plant_fiber".into(), 7, 1)));
        assert!(Entry::Material("wood".into(), 2, 0).weapon().is_none());
        assert_eq!(
            Entry::Material("arco_longo_ipe".into(), 1, 0).weapon(),
            Some(4)
        );
    }
}
