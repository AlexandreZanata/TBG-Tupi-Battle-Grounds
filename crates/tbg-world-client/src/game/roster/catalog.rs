//! Bilingual appearance records shared by selection, scene attachment and voice routing.

use super::super::i18n::Locale;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Deserialize)]
pub(in crate::game) struct Appearance {
    pub id: String,
    pub voice: String,
    name: BTreeMap<String, String>,
    description: BTreeMap<String, String>,
}

impl Appearance {
    pub(super) fn name(&self, locale: Locale) -> &str {
        &self.name[locale.code()]
    }
    pub(super) fn description(&self, locale: Locale) -> &str {
        &self.description[locale.code()]
    }
}

#[derive(Deserialize)]
struct Catalog {
    appearances: Vec<Appearance>,
}

static ROSTER: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../content/appearances.json"))
        .expect("the packaged appearance catalog must be valid")
});

pub(in crate::game) fn entries() -> &'static [Appearance] {
    &ROSTER.appearances
}
pub(in crate::game) fn selected(id: &str) -> &'static Appearance {
    entries()
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or(&entries()[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appearance_bytes_resolve_to_localized_playable_characters() {
        let ids = entries()
            .iter()
            .map(|look| look.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["human_base", "frontier_soldier", "relic_scout"]);
        assert_eq!(selected("retired").id, ids[0]);
        for look in entries() {
            for locale in [Locale::PtBr, Locale::EnUs] {
                assert!(!look.name(locale).is_empty());
                assert!(!look.description(locale).is_empty());
            }
            assert!(!look.voice.is_empty());
        }
    }
}
