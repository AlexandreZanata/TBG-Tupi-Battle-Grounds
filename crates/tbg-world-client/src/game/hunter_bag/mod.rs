//! The player inventory, field references and server-confirmed quick weapon loadout.

mod catalog;
pub(in crate::game) use catalog::{healing, icon as item_icon, item_title, tr};
mod detail;
mod interaction;
mod layout;
mod live;
mod model;
mod quickbar;
mod widgets;

use crate::game::i18n::Locale;
use bevy::prelude::*;
pub(super) use interaction::update;
pub(super) use layout::setup;
pub(super) use live::refresh as refresh_live;
use model::{Entry, Sort, Tab};

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Action {
    Toggle,
    Tab(Tab),
    Sort,
    Page(i8),
    Inspect(usize),
    Weapon(u8),
    /// ECO04: arm the carried weapon instance at this belt position.
    Arm(u8),
    Equip,
    /// Toggle mount/dismount (`[F]` via medallion click).
    ToggleMount,
    /// Trigger mount melee strike (`[E]` via hotbar click).
    Strike,
    /// Consume healing remedy index `0 | 1 | 2` (`5` / `6` / `7` hotbar slots).
    ConsumeRemedy(usize),
}

#[derive(Resource, Default)]
pub(in crate::game) struct HunterBagState {
    pub open: bool,
    pub active_bag: u8,
    pub requested_weapon: Option<u8>,
    pub requested_arm: Option<u8>,
    pub(in crate::game) action: Option<Action>,
    tab: Tab,
    sort: Sort,
    page: usize,
    inspected: Option<Entry>,
}

/// Category label, stack limit and catalog value of an item, for merchant counters (ECO02).
pub(in crate::game) fn item_facts(locale: Locale, id: &str) -> Option<(&'static str, u16, u32)> {
    model::read_item(id).map(|i| {
        (
            catalog::category(locale, &i.category),
            i.max_stack,
            i.base_value,
        )
    })
}

/// The catalog description and rarity (0 common … 3 legendary) of an item, when it has them.
pub(in crate::game) fn item_notes(locale: Locale, id: &str) -> (Option<&'static str>, u8) {
    model::read_item(id).map_or((None, 0), |i| {
        let text = if locale == Locale::PtBr {
            i.description_pt.as_deref()
        } else {
            i.description_en.as_deref()
        };
        (text, i.rarity)
    })
}

pub(in crate::game) fn settlement_quest_names(locale: Locale) -> Vec<String> {
    crate::game::chronicles::catalog::catalog()
        .quests
        .iter()
        .take(3)
        .map(|q| catalog::quest_title(locale, q).to_owned())
        .collect()
}

pub(in crate::game) fn settlement_recipe_previews(
    locale: Locale,
    ids: &[&str],
) -> Vec<(String, String)> {
    ids.iter()
        .filter_map(|key| catalog::RECIPES.iter().find(|r| r.id == *key))
        .map(|r| {
            (
                catalog::icon(&r.output_item_id).into(),
                catalog::recipe_title(locale, r).to_owned(),
            )
        })
        .collect()
}
