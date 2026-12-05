//! Owned dinosaur cards and authoritative mount selection at the city stable (ADR-0030):
//! one card per owned individual (ADR-0052), so two animals of one coat are told apart and
//! chosen by their MountInstanceId.

mod interaction;
mod layout;
mod ledger;

pub(super) use interaction::update;
pub(super) use layout::{cards, setup};

use crate::frontier_ui as theme;
use bevy::prelude::*;

pub(super) const CARD_BG: Color = theme::CARD;
pub(super) const BORDER_BRASS: Color = theme::BORDER;
pub(super) const BORDER_ACTIVE: Color = theme::GOLD;
pub(super) const TEXT_IVORY: Color = theme::IVORY;
pub(super) const TEXT_MUTED: Color = theme::SECONDARY;
pub(super) const TEXT_GOLD: Color = theme::GOLD;
/// Cards on one page of the stable.
pub(super) const PAGE: usize = 8;

#[derive(Resource, Default)]
pub(in crate::game) struct StableUiState {
    pub in_zone: bool,
    pub open: bool,
    /// Pending mount catalog key requested by a scripted tour (the coat's first individual).
    pub requested_mount: Option<&'static str>,
    /// Pending individual chosen on a card or with the keyboard.
    pub requested_instance: Option<u64>,
    /// The individuals on the shown page, in card order.
    pub cards: Vec<u64>,
    pub page: usize,
}

#[derive(Component)]
pub(super) struct StableModal;

#[derive(Component)]
pub(super) struct StableGrid;

#[derive(Component)]
pub(super) struct StableCloseButton;

/// A card: the individual it selects.
#[derive(Component)]
pub(super) struct StableMountButton(pub(super) u64);

#[derive(Component)]
pub(super) struct StablePageButton(pub(super) i32);

#[derive(Component)]
pub(super) enum StableLabel {
    Fixed(crate::game::i18n::TextKey),
}
