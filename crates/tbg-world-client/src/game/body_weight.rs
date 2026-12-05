//! Body weight readouts: the ADR-0044 physics profile mass of a body, as the stat panels show it.
//!
//! Presentation only. The authority already resolves every body contact with these masses
//! (the heavier body resists more and pushes the lighter one further), so the panels read
//! the same catalog values instead of keeping a second table. A ridden mount and its rider
//! are one physical set; genes never change a profile, so an individual weighs what its form
//! weighs.

use tbg_world_core::content::{Catalog, DefinitionKind};
use tbg_world_protocol::EntityLife;

use super::i18n::{self, Locale, TextKey};

/// The profile mass of one content key, in kg; `None` without a physics catalog entry.
pub(super) fn profile_kg(catalog: &Catalog, key: &str) -> Option<u32> {
    Some(catalog.physics()?.profile(key)?.mass_kg)
}

/// The explorer's own weight, on foot.
pub(super) fn rider_kg(catalog: &Catalog) -> Option<u32> {
    profile_kg(catalog, catalog.mount().rider().key())
}

/// What a snapshot row weighs in contact: a ridden mount carries its rider's weight.
pub(super) fn row_kg(catalog: &Catalog, content_ref: u16, life: EntityLife) -> Option<u32> {
    let id = catalog.definition_id(content_ref)?;
    let own = profile_kg(catalog, id.key)?;
    let ridden = id.kind == DefinitionKind::Mount && life != EntityLife::Parked;
    Some(if ridden {
        own.saturating_add(rider_kg(catalog).unwrap_or(0))
    } else {
        own
    })
}

/// "7.000 kg" in Portuguese, "7,000 kg" in English.
pub(super) fn kg(locale: Locale, kg: u32) -> String {
    let separator = if locale == Locale::PtBr { '.' } else { ',' };
    let digits = kg.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3 + 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(separator);
        }
        grouped.push(digit);
    }
    grouped.push_str(" kg");
    grouped
}

/// "Peso 50 kg" / "Weight 50 kg".
pub(super) fn labelled(locale: Locale, kg_value: u32) -> String {
    format!(
        "{} {}",
        i18n::tr(locale, TextKey::WeightLabel),
        kg(locale, kg_value)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_group_thousands_per_locale() {
        assert_eq!(kg(Locale::PtBr, 4), "4 kg");
        assert_eq!(kg(Locale::PtBr, 550), "550 kg");
        assert_eq!(kg(Locale::PtBr, 7_000), "7.000 kg");
        assert_eq!(kg(Locale::EnUs, 15_000), "15,000 kg");
        assert_eq!(kg(Locale::EnUs, 1_234_567), "1,234,567 kg");
        assert_eq!(labelled(Locale::PtBr, 80), "Peso 80 kg");
        assert_eq!(labelled(Locale::EnUs, 80), "Weight 80 kg");
    }

    #[test]
    fn adr0044_shipped_weights_follow_size_and_a_rider_joins_the_set() {
        let catalog = Catalog::shipped().expect("shipped catalog");
        let rider = rider_kg(&catalog).expect("rider profile");
        let raptor = profile_kg(&catalog, "starter-mount-adult").expect("raptor profile");
        let capybara = profile_kg(&catalog, "capybara").expect("capybara profile");
        let rex = profile_kg(&catalog, "tyrannosaurus-rex").expect("rex profile");
        assert!(capybara < rider && rider < raptor && raptor < rex);
        let content_ref = |kind, key| {
            catalog
                .content_ref(tbg_world_core::content::ContentId { kind, key })
                .expect("public definition")
        };
        let mount = content_ref(DefinitionKind::Mount, "starter-mount-adult");
        assert_eq!(
            row_kg(&catalog, mount, EntityLife::Live),
            Some(raptor + rider)
        );
        assert_eq!(row_kg(&catalog, mount, EntityLife::Parked), Some(raptor));
        let on_foot = content_ref(DefinitionKind::Rider, catalog.mount().rider().key());
        assert_eq!(row_kg(&catalog, on_foot, EntityLife::Live), Some(rider));
    }
}
