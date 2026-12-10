//! Localized names of the Creature Lab expansion species (ADR-0071) in `pt-BR` and `en-US`.

use super::Locale;

/// Full display names: (key, `pt-BR`, `en-US`).
const NAMES: [(&str, &str, &str); 30] = [
    ("protypotherium", "Protipotério", "Protypotherium"),
    ("ubirajara", "Ubirajara", "Ubirajara"),
    ("chilesaurus", "Chilessauro", "Chilesaurus"),
    ("noasaurus", "Noassauro", "Noasaurus"),
    ("talenkauen", "Talenkauen", "Talenkauen"),
    ("protocyon", "Protócion", "Protocyon"),
    ("borhyaena", "Boriena", "Borhyaena"),
    ("hippidion", "Hipídion", "Hippidion"),
    ("macrauchenia", "Macrauquênia", "Macrauchenia"),
    ("unenlagia", "Unenlágia", "Unenlagia"),
    ("thylacosmilus", "Tilacosmilo", "Thylacosmilus"),
    ("dinodontosaurus", "Dinodontossauro", "Dinodontosaurus"),
    ("herrerasaurus", "Herrerassauro", "Herrerasaurus"),
    ("pampaphoneus", "Pampafoneu", "Pampaphoneus"),
    ("prestosuchus", "Prestossuco", "Prestosuchus"),
    ("saltasaurus", "Saltassauro", "Saltasaurus"),
    ("skorpiovenator", "Escorpiovenator", "Skorpiovenator"),
    ("glyptodon", "Gliptodonte", "Glyptodon"),
    ("doedicurus", "Doedicuro", "Doedicurus"),
    ("tupandactylus", "Tupandáctilo", "Tupandactylus"),
    ("stupendemys", "Estupêndemis", "Stupendemys"),
    ("prionosuchus", "Prionossuco", "Prionosuchus"),
    ("purussaurus", "Purussauro", "Purussaurus"),
    (
        "brachytrachelopan",
        "Braquitraquelopan",
        "Brachytrachelopan",
    ),
    ("amargasaurus", "Amargassauro", "Amargasaurus"),
    ("maip", "Maip", "Maip"),
    ("arctotherium", "Urso-de-cara-curta", "Short-faced Bear"),
    ("notiomastodon", "Notiomastodonte", "Notiomastodon"),
    (
        "smilodon-populator",
        "Tigre-dentes-de-sabre",
        "Sabertooth Cat",
    ),
    ("giganotosaurus", "Giganotossauro", "Giganotosaurus"),
];

/// Compact labels for tight HUD rows: (key, `pt-BR`, `en-US`).
const SHORT: [(&str, &str, &str); 30] = [
    ("protypotherium", "Protipotério", "Protypotherium"),
    ("ubirajara", "Ubirajara", "Ubirajara"),
    ("chilesaurus", "Chilessauro", "Chilesaurus"),
    ("noasaurus", "Noassauro", "Noasaurus"),
    ("talenkauen", "Talenkauen", "Talenkauen"),
    ("protocyon", "Protócion", "Protocyon"),
    ("borhyaena", "Boriena", "Borhyaena"),
    ("hippidion", "Hipídion", "Hippidion"),
    ("macrauchenia", "Macrauquênia", "Macrauchenia"),
    ("unenlagia", "Unenlágia", "Unenlagia"),
    ("thylacosmilus", "Tilacosmilo", "Thylacosmilus"),
    ("dinodontosaurus", "Dinodontossauro", "Dinodontosaurus"),
    ("herrerasaurus", "Herrerassauro", "Herrerasaurus"),
    ("pampaphoneus", "Pampafoneu", "Pampaphoneus"),
    ("prestosuchus", "Prestossuco", "Prestosuchus"),
    ("saltasaurus", "Saltassauro", "Saltasaurus"),
    ("skorpiovenator", "Escorpiovenator", "Skorpiovenator"),
    ("glyptodon", "Gliptodonte", "Glyptodon"),
    ("doedicurus", "Doedicuro", "Doedicurus"),
    ("tupandactylus", "Tupandáctilo", "Tupandactylus"),
    ("stupendemys", "Estupêndemis", "Stupendemys"),
    ("prionosuchus", "Prionossuco", "Prionosuchus"),
    ("purussaurus", "Purussauro", "Purussaurus"),
    (
        "brachytrachelopan",
        "Braquitraquelopan",
        "Brachytrachelopan",
    ),
    ("amargasaurus", "Amargassauro", "Amargasaurus"),
    ("maip", "Maip", "Maip"),
    ("arctotherium", "Urso-cara-curta", "Short-faced Bear"),
    ("notiomastodon", "Notiomastodonte", "Notiomastodon"),
    ("smilodon-populator", "Dentes-de-sabre", "Sabertooth"),
    ("giganotosaurus", "Giganotossauro", "Giganotosaurus"),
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

/// The full name of a Creature Lab expansion species, if `key` is one.
pub(super) fn display_name(locale: Locale, key: &str) -> Option<&'static str> {
    pick(&NAMES, locale, key)
}

/// The compact label of a Creature Lab expansion species, if `key` is one.
pub(super) fn short_label(locale: Locale, key: &str) -> Option<&'static str> {
    pick(&SHORT, locale, key)
}

#[cfg(test)]
mod tests {
    use super::super::{Locale, display_name, short_species_label};
    use super::{NAMES, SHORT};
    use tbg_world_core::content::CREATURE_EXPANSION_ORDER;

    #[test]
    fn adr0071_every_expansion_species_has_both_names_and_labels() {
        assert_eq!(NAMES.map(|(key, ..)| key), CREATURE_EXPANSION_ORDER);
        assert_eq!(SHORT.map(|(key, ..)| key), CREATURE_EXPANSION_ORDER);
        for (key, pt_br, en_us) in NAMES {
            assert_eq!(display_name(Locale::PtBr, key), pt_br);
            assert_eq!(display_name(Locale::EnUs, key), en_us);
        }
        for (key, pt_br, en_us) in SHORT {
            assert_eq!(short_species_label(Locale::PtBr, key), pt_br);
            assert_eq!(short_species_label(Locale::EnUs, key), en_us);
            assert!(pt_br.chars().count() <= 22 && en_us.chars().count() <= 22);
        }
        assert_eq!(
            display_name(Locale::PtBr, "smilodon-populator"),
            "Tigre-dentes-de-sabre"
        );
    }
}
