//! The player inventory, field references and server-confirmed quick weapon loadout.

mod catalog;
pub(in crate::game) use catalog::{icon as item_icon, item_title, tr};
mod detail;
mod interaction;
mod layout;
mod model;
mod widgets;

use crate::game::i18n::Locale;
use bevy::prelude::*;
pub(super) use interaction::update;
pub(super) use layout::setup;
use model::{Entry, Sort, Tab};

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Action {
    Toggle,
    Tab(Tab),
    Sort,
    Page(i8),
    Inspect(usize),
    Weapon(u8),
    Equip,
}

#[derive(Resource, Default)]
pub(in crate::game) struct HunterBagState {
    pub open: bool,
    pub active_bag: u8,
    pub requested_weapon: Option<u8>,
    pub(in crate::game) action: Option<Action>,
    tab: Tab,
    sort: Sort,
    page: usize,
    inspected: Option<Entry>,
}
