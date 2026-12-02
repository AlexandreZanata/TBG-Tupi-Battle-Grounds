//! Shared Frontier HUD color tokens and i18n formatting bridges (`ADR-0030`).

use bevy::prelude::*;
use tbg_world_core::RegionId;

use crate::game::{ClientStatus, i18n};

pub(in crate::game) const PANEL_BG: Color = Color::srgba(0.066, 0.085, 0.076, 0.96);
pub(in crate::game) const CARD_BG: Color = Color::srgb(0.15, 0.17, 0.14);
pub(in crate::game) const PANEL_BORDER: Color = Color::srgb(0.60, 0.49, 0.32);
pub(in crate::game) const TEXT_IVORY: Color = Color::srgb(0.96, 0.93, 0.84);
pub(in crate::game) const TEXT_MUTED: Color = Color::srgb(0.76, 0.77, 0.69);
pub(in crate::game) const TEXT_GOLD: Color = Color::srgb(0.98, 0.80, 0.46);
pub(super) const HP_FILL: Color = Color::srgb(0.68, 0.20, 0.15);
pub(super) const HP_BG: Color = Color::srgb(0.20, 0.12, 0.10);
pub(super) const READY_FILL: Color = Color::srgb(0.45, 0.77, 0.64);
pub(super) const RELOAD_FILL: Color = Color::srgb(0.90, 0.66, 0.33);

pub(in crate::game) fn panel_finish() -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::new(
        LinearGradient::TO_BOTTOM_RIGHT,
        vec![
            ColorStop::auto(Color::srgb(0.19, 0.20, 0.16)),
            ColorStop::percent(Color::srgb(0.102, 0.124, 0.11), 32.),
            ColorStop::auto(Color::srgb(0.068, 0.084, 0.078)),
        ],
    ))
}

pub(in crate::game) fn display_name(locale: i18n::Locale, key: &str) -> String {
    i18n::display_name(locale, key)
}

pub(super) fn region_name(locale: i18n::Locale, region: RegionId) -> Option<&'static str> {
    i18n::region_name(locale, region)
}

pub(super) fn status_label(locale: i18n::Locale, status: ClientStatus) -> &'static str {
    status.localized_label(locale)
}
