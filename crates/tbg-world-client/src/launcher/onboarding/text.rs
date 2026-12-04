//! Bilingual onboarding wording: catalog display names, rarity names and colours, decimals.

use super::receipt::Rarity;
use crate::{game::i18n::Locale, launcher::account::wording as w};
use bevy::color::Color;

/// Display name of a starter dinosaur or weapon key; unknown keys are prettified.
pub(super) fn name(key: &str, l: Locale) -> String {
    match key {
        "starter-mount" => "Raptor".to_owned(),
        "arco-explorador" => w(l, "Explorer's Bow", "Arco de Explorador").to_owned(),
        _ => key
            .split(['-', '_'])
            .filter(|part| !part.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

pub(super) fn rarity(r: Rarity, l: Locale) -> &'static str {
    match r {
        Rarity::Common => w(l, "Common", "Comum"),
        Rarity::Uncommon => w(l, "Uncommon", "Incomum"),
        Rarity::Rare => w(l, "Rare", "Rara"),
        Rarity::Legendary => w(l, "Legendary", "Lendária"),
        Rarity::Mythic => w(l, "Mythic", "Mítica"),
    }
}

/// The same rarity colours as the in-game dinosaur panel.
pub(super) fn rarity_color(r: Rarity) -> Color {
    match r {
        Rarity::Common => Color::srgb(0.78, 0.76, 0.72),
        Rarity::Uncommon => Color::srgb(0.45, 0.80, 0.42),
        Rarity::Rare => Color::srgb(0.38, 0.62, 0.95),
        Rarity::Legendary => Color::srgb(0.72, 0.45, 0.92),
        Rarity::Mythic => Color::srgb(0.98, 0.80, 0.30),
    }
}

pub(super) fn genes(l: Locale) -> [&'static str; 4] {
    [
        w(l, "Vitality", "Vitalidade"),
        w(l, "Strength", "Força"),
        w(l, "Resistance", "Resistência"),
        w(l, "Agility", "Agilidade"),
    ]
}

/// A value given in hundredths, rounded half up to one decimal with the locale's separator.
pub(super) fn hundredths(value: u32, l: Locale) -> String {
    let tenths = value.saturating_add(5) / 10;
    let separator = if l == Locale::PtBr { ',' } else { '.' };
    format!("{}{separator}{}", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_numbers_and_names_read_naturally_in_both_locales() {
        assert_eq!(hundredths(6975, Locale::EnUs), "69.8");
        assert_eq!(hundredths(15 * 20, Locale::PtBr), "3,0");
        assert_eq!(name("arco-explorador", Locale::PtBr), "Arco de Explorador");
        assert_eq!(name("terror_bird-alpha", Locale::EnUs), "Terror Bird Alpha");
    }
}
