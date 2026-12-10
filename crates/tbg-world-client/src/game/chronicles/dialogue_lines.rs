//! Bilingual ambient and action-response lines shared with the local recording manifest.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

use super::catalog::{Localized, tr};
use crate::game::i18n::Locale;

#[derive(Deserialize)]
pub(in crate::game) struct VoiceProfile {
    pub name: String,
    barks: Vec<Localized>,
}

#[derive(Deserialize)]
struct Cast {
    profiles: BTreeMap<String, VoiceProfile>,
}

fn cast() -> &'static Cast {
    static CAST: OnceLock<Cast> = OnceLock::new();
    CAST.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../../content/audio/npc_voices.json"))
            .expect("the source NPC cast is checked before packaging")
    })
}

pub(in crate::game) fn profile(id: &str) -> Option<&'static VoiceProfile> {
    cast().profiles.get(id)
}

pub(in crate::game) fn bark(id: &str, index: usize, locale: Locale) -> Option<&'static str> {
    profile(id)?.barks.get(index).map(|line| tr(locale, line))
}

pub(super) fn action(cue: &str, locale: Locale) -> Option<&'static str> {
    static CUES: OnceLock<BTreeMap<String, Localized>> = OnceLock::new();
    CUES.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../../content/audio/npc_cues.json"))
            .expect("the source action cues are checked before packaging")
    })
    .get(cue)
    .map(|line| tr(locale, line))
}
