//! Shared HUD palette and i18n formatting bridges.

use bevy::prelude::*;

use crate::game::{ClientStatus, i18n};

pub(in crate::game) use crate::frontier_ui::{
    BRONZE as PANEL_BORDER, CARD as CARD_BG, GOLD_BRIGHT as TEXT_GOLD, IVORY as TEXT_IVORY,
    SECONDARY as TEXT_MUTED, SURFACE as PANEL_BG,
};
pub(super) const HP_BG: Color = Color::srgb(0.20, 0.12, 0.10);
pub(super) const READY_FILL: Color = Color::srgb(0.45, 0.77, 0.64);
pub(super) const RELOAD_FILL: Color = Color::srgb(0.90, 0.66, 0.33);

pub(in crate::game) fn display_name(locale: i18n::Locale, key: &str) -> String {
    i18n::display_name(locale, key)
}

pub(super) fn status_label(locale: i18n::Locale, status: ClientStatus) -> &'static str {
    status.localized_label(locale)
}
