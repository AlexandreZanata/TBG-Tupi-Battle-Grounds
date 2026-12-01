//! Bottom-left Hunter's Bags ("Bolsas de Cacador") HUD button, inventory drawer,
//! and live weapon equipment switcher (`ADR-0030`).

mod interaction;
mod layout;

use bevy::prelude::*;

pub(super) use interaction::update;
pub(super) use layout::setup;

/// Local Hunter's Bag state (equipped bag tier + drawer open + scripted tour control).
#[derive(Resource, Default)]
pub(super) struct HunterBagState {
    pub open: bool,
    /// `0` = Bolsa de Cacador (6 slots), `1` = Mochila de Explorador (12 slots).
    pub active_bag: u8,
    /// Pending authoritative weapon selection requested via UI click, hotkey, or tour.
    pub requested_weapon: Option<u8>,
}

#[derive(Resource)]
pub(super) struct BagUiIcons {
    pub(super) bags: Vec<Handle<Image>>,
    pub(super) weapons: Vec<Handle<Image>>,
}
