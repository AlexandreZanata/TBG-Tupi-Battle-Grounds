//! Shared Frontier HUD color tokens and i18n formatting bridges (`ADR-0030`).

use bevy::prelude::*;
use tbg_world_core::RegionId;

use crate::game::{ClientStatus, i18n};

pub(super) const PANEL_BG: Color = Color::srgba(0.08, 0.06, 0.05, 0.84);
pub(super) const PANEL_BORDER: Color = Color::srgb(0.64, 0.49, 0.24);
pub(super) const TEXT_IVORY: Color = Color::srgb(0.96, 0.91, 0.78);
pub(super) const TEXT_MUTED: Color = Color::srgb(0.76, 0.72, 0.63);
pub(super) const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.32);
pub(super) const HP_FILL: Color = Color::srgb(0.78, 0.18, 0.16);
pub(super) const HP_BG: Color = Color::srgba(0.22, 0.08, 0.08, 0.85);
pub(super) const READY_FILL: Color = Color::srgb(0.26, 0.76, 0.46);
pub(super) const RELOAD_FILL: Color = Color::srgb(0.94, 0.62, 0.18);

pub(in crate::game) fn display_name(locale: i18n::Locale, key: &str) -> String {
    i18n::display_name(locale, key)
}

pub(super) fn region_name(locale: i18n::Locale, region: RegionId) -> Option<&'static str> {
    i18n::region_name(locale, region)
}

pub(super) fn status_label(locale: i18n::Locale, status: ClientStatus) -> &'static str {
    status.localized_label(locale)
}
