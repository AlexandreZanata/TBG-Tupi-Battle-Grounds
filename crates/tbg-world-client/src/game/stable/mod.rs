//! Casa da Montaria (Mount Stable) proximity prompt & unlocked dinosaur switcher panel (ADR-0030).
//!
//! When the local player enters or approaches Casa da Montaria in Explorer Outpost,
//! displays a discreet Dino Storm-style prompt and opens the 7-dinosaur stable modal.

mod interaction;
mod layout;

pub(super) use interaction::update;
pub(super) use layout::setup;

use bevy::prelude::*;

pub(super) const PANEL_BG: Color = Color::srgba(0.08, 0.06, 0.05, 0.92);
pub(super) const CARD_BG: Color = Color::srgba(0.14, 0.10, 0.07, 0.95);
pub(super) const BORDER_BRASS: Color = Color::srgb(0.68, 0.52, 0.25);
pub(super) const BORDER_ACTIVE: Color = Color::srgb(0.98, 0.78, 0.30);
pub(super) const TEXT_IVORY: Color = Color::srgb(0.96, 0.91, 0.78);
pub(super) const TEXT_MUTED: Color = Color::srgb(0.75, 0.70, 0.60);
pub(super) const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.30);

#[derive(Resource, Default)]
pub(super) struct StableUiState {
    pub in_zone: bool,
    pub open: bool,
    /// Pending mount catalog key requested via click or scripted tour.
    pub requested_mount: Option<&'static str>,
}

#[derive(Component)]
pub(super) struct StablePromptButton;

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
}
