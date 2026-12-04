//! Localized descriptions of the playable humans, read from the shared appearance catalog.

use crate::game::i18n::Locale;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Deserialize)]
struct Entry {
    id: String,
    description: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct File {
    appearances: Vec<Entry>,
}

// The same file feeds the in-game selection and the server, so the wording never drifts.
static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    serde_json::from_str::<File>(include_str!("../../../../../content/appearances.json"))
        .map(|file| file.appearances)
        .unwrap_or_default()
});

pub(super) fn description(id: &str, l: Locale) -> &'static str {
    ENTRIES
        .iter()
        .find(|entry| entry.id == id)
        .and_then(|entry| entry.description.get(l.code()))
        .map_or("", String::as_str)
}
