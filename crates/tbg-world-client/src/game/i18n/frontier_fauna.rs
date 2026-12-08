//! Localized names of the Frontier Fauna Library species (ADR-0069) in `pt-BR` and `en-US`.

use super::Locale;

/// Full display names: (key, `pt-BR`, `en-US`).
const NAMES: [(&str, &str, &str); 7] = [
    ("protoceratops", "Protocerátops", "Protoceratops"),
    ("oviraptor", "Oviraptor", "Oviraptor"),
    ("woolly-mammoth", "Mamute-lanoso", "Woolly Mammoth"),
    (
        "woolly-mammoth-alpha",
        "Mamute-lanoso Alfa",
        "Alpha Woolly Mammoth",
    ),
    ("woolly-rhino", "Rinoceronte-lanoso", "Woolly Rhino"),
    ("dire-wolf", "Lobo-terrível", "Dire Wolf"),
    ("megalania", "Megalânia", "Megalania"),
];

/// Compact labels for tight HUD rows: (key, `pt-BR`, `en-US`).
const SHORT: [(&str, &str, &str); 7] = [
    ("protoceratops", "Protocerátops", "Protoceratops"),
    ("oviraptor", "Oviraptor", "Oviraptor"),
    ("woolly-mammoth", "Mamute", "Mammoth"),
    ("woolly-mammoth-alpha", "Mamute Alfa", "Alpha Mammoth"),
    ("woolly-rhino", "Rinoceronte", "Woolly Rhino"),
    ("dire-wolf", "Lobo-terrível", "Dire Wolf"),
    ("megalania", "Megalânia", "Megalania"),
];

fn pick(
    table: &[(&str, &'static str, &'static str)],
    locale: Locale,
    key: &str,
) -> Option<&'static str> {
    table
        .iter()
        .find(|(known, _, _)| *known == key)
        .map(|(_, pt_br, en_us)| match locale {
            Locale::PtBr => *pt_br,
            Locale::EnUs => *en_us,
        })
}

/// The full name of a Frontier Fauna species or its alpha, if `key` is one.
pub(super) fn display_name(locale: Locale, key: &str) -> Option<&'static str> {
    pick(&NAMES, locale, key)
}

/// The compact label of a Frontier Fauna species or its alpha, if `key` is one.
pub(super) fn short_label(locale: Locale, key: &str) -> Option<&'static str> {
    pick(&SHORT, locale, key)
}

#[cfg(test)]
mod tests {
    use super::super::{Locale, display_name, short_species_label};
    use super::{NAMES, SHORT};

    #[test]
    fn adr0069_every_frontier_species_has_both_names_and_labels() {
        for (key, pt_br, en_us) in NAMES {
            assert_eq!(display_name(Locale::PtBr, key), pt_br);
            assert_eq!(display_name(Locale::EnUs, key), en_us);
            assert!(SHORT.iter().any(|(short, _, _)| *short == key), "{key}");
        }
        for (key, pt_br, en_us) in SHORT {
            assert_eq!(short_species_label(Locale::PtBr, key), pt_br);
            assert_eq!(short_species_label(Locale::EnUs, key), en_us);
            assert!(pt_br.chars().count() <= 22 && en_us.chars().count() <= 22);
        }
        assert_eq!(
            display_name(Locale::PtBr, "woolly-mammoth-alpha"),
            "Mamute-lanoso Alfa"
        );
        assert_eq!(
            short_species_label(Locale::EnUs, "unknown-kind"),
            "unknown-kind"
        );
    }
}
