//! Owned mount cards and authoritative mount selection at the city stable (ADR-0030).

mod interaction;
mod layout;
mod ledger;

pub(super) use interaction::update;
pub(super) use layout::setup;

use bevy::prelude::*;

pub(super) const CARD_BG: Color = crate::game::hud::theme::CARD_BG;
pub(super) const BORDER_BRASS: Color = crate::game::hud::theme::PANEL_BORDER;
pub(super) const BORDER_ACTIVE: Color = crate::game::hud::theme::TEXT_GOLD;
pub(super) const TEXT_IVORY: Color = crate::game::hud::theme::TEXT_IVORY;
pub(super) const TEXT_MUTED: Color = crate::game::hud::theme::TEXT_MUTED;
pub(super) const TEXT_GOLD: Color = crate::game::hud::theme::TEXT_GOLD;

#[derive(Resource, Default)]
pub(super) struct StableUiState {
    pub in_zone: bool,
    pub open: bool,
    /// Pending mount catalog key requested via click or scripted tour.
    pub requested_mount: Option<&'static str>,
}

#[derive(Component)]
pub(super) struct StableModal;

#[derive(Component)]
pub(super) struct StableCloseButton;

#[derive(Component)]
pub(super) struct StableMountButton(pub(super) &'static str);

#[derive(Component)]
pub(super) enum StableLabel {
    Fixed(crate::game::i18n::TextKey),
    MountName(&'static str),
    MountRole(u8),
    MountSpeed(&'static str),
    /// The card's own experience from the private stable ledger (ADR-0031).
    MountExperience(&'static str),
}
