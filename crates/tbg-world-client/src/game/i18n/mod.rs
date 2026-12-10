//! Full bilingual i18n (`pt-BR` and `en-US`) with OS/browser locale auto-detection.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use tbg_world_core::content::RegionDefinition;

mod creature_expansion;
mod en_us;
mod frontier_fauna;
mod pt_br;
#[cfg(test)]
mod tests;

/// Active display and voice language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Locale {
    PtBr,
    EnUs,
}

impl Locale {
    pub const fn code(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::EnUs => "en-US",
        }
    }

    #[allow(dead_code)]
    pub const fn asset_dir(self) -> &'static str {
        match self {
            Self::PtBr => "pt_br",
            Self::EnUs => "en_us",
        }
    }
}

/// User preference allowing automatic OS/browser detection or explicit override.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguagePreference {
    #[default]
    Auto,
    PtBr,
    EnUs,
}

impl LanguagePreference {
    pub fn resolve(self) -> Locale {
        match self {
            Self::Auto => detect_system_locale(),
            Self::PtBr => Locale::PtBr,
            Self::EnUs => Locale::EnUs,
        }
    }
}

/// Parse BCP-47 / POSIX locale tag (e.g. `pt_BR.UTF-8`, `pt-PT`, `en-US`) into `Locale`.
pub fn parse_locale_tag(tag: &str) -> Locale {
    let trimmed = tag.trim().to_ascii_lowercase();
    if trimmed == "pt" || trimmed.starts_with("pt_") || trimmed.starts_with("pt-") {
        Locale::PtBr
    } else {
        Locale::EnUs
    }
}

/// Detect the device language on Linux, Windows, or Web browsers.
pub fn detect_system_locale() -> Locale {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(lang) = web_sys::window().and_then(|w| w.navigator().language()) {
            return parse_locale_tag(&lang);
        }
        return Locale::EnUs;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        for var in ["TBG_LANG", "LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
            if let Ok(val) = std::env::var(var)
                && !val.trim().is_empty()
                && val != "C"
                && val != "POSIX"
            {
                return parse_locale_tag(&val);
            }
        }
        #[cfg(target_os = "windows")]
        if let Some(tag) = detect_windows_locale() {
            return parse_locale_tag(&tag);
        }
        Locale::EnUs
    }
}

#[cfg(target_os = "windows")]
fn detect_windows_locale() -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
    }
    let mut buf = [0u16; 85];
    // SAFETY: Stack buffer of 85 UTF-16 code units meets Windows LOCALE_NAME_MAX_LENGTH.
    let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if len > 1 {
        Some(String::from_utf16_lossy(&buf[..(len as usize - 1)]))
    } else {
        None
    }
}

/// Shared OFL Unicode UI font handle supporting all Portuguese diacritics cleanly across platforms.
#[derive(Clone, Resource)]
pub struct UiFont(pub Handle<Font>);

/// Build a `TextFont` backed by our bundled OFL sans-serif Unicode font.
pub fn ui_text_font(font: &UiFont, size: f32) -> TextFont {
    TextFont::from_font_size(size).with_font(font.0.clone())
}

/// Exhaustive compile-checked UI text keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKey {
    GameTitle,
    #[allow(dead_code)]
    CompassForest,
    #[allow(dead_code)]
    CompassOutpost,
    StatusConnecting,
    StatusAwaitingRegion,
    StatusAwaitingBaseline,
    StatusConnected,
    StatusRecovering,
    ClosePeerClosed,
    CloseSuperseded,
    CloseCredentialExpired,
    CloseDetached,
    CloseDraining,
    CloseTimedOut,
    CloseVersionMismatch,
    CloseProtocol,
    CloseBufferFull,
    CloseUnavailable,
    AlertReconnect,
    AlertOutOfRange,
    AlertLoadingModels,
    AlertRegistryFailed,
    AlertFallbackActive,
    AlertPassageUnavailable,
    AlertPassageAborted,
    AlertTravelingPrefix,
    DefeatedRespawning,
    ReloadingSuffix,
    RosterButton,
    HelpButton,
    SettingsButton,
    ControlsHelpBody,
    TargetFallback,
    FormJuvenile,
    FormAdult,
    FormAlpha,
    FormElder,
    FormMax,
    ProgressOnFoot,
    BagTitleHunter,
    BagTitleExplorer,
    StableTitle,
    StableSubtitle,
    StableCloseButton,
    AutoFarmHeader,
    AutoFarmActivePrefix,
    AutoFarmCollect,
    SettingsTitle,
    SettingsClose,
    SettingsLanguage,
    SettingsLangAuto,
    SettingsLangPt,
    SettingsLangEn,
    SettingsMasterVolume,
    SettingsAmbientVolume,
    SettingsSfxVolume,
    SettingsVoiceVolume,
    SettingsDialogueVolume,
    SettingsDialogueCaptions,
    SettingsMuted,
    SettingsPeriodicBarks,
    SettingsOn,
    SettingsOff,
    SettingsSavedHint,
    ExplorerPrefix,
    ParkedMountPrefix,
    OnFootTag,
    FollowingHint,
    NearbyPlayersSuffix,
    WeightLabel,
    WeightWithRider,
    WeightWithMount,
    MoonNew,
    MoonWaxingCrescent,
    MoonFirstQuarter,
    MoonWaxingGibbous,
    MoonFull,
    MoonWaningGibbous,
    MoonLastQuarter,
    MoonWaningCrescent,
    StaminaLabel,
    StaminaWinded,
}

/// Translate a compile-checked `TextKey` for `locale`.
pub const fn tr(locale: Locale, key: TextKey) -> &'static str {
    match locale {
        Locale::PtBr => pt_br::str_for(key),
        Locale::EnUs => en_us::str_for(key),
    }
}

pub fn region_name(locale: Locale, region: &RegionDefinition) -> &str {
    match locale {
        Locale::PtBr => region.name_pt_br(),
        Locale::EnUs => region.name_en_us(),
    }
}

pub fn display_name(locale: Locale, key: &str) -> String {
    let translated = match (locale, key) {
        (Locale::PtBr, "ancestral-brontosaurus") => Some("Brontossauro Ancestral"),
        (Locale::EnUs, "ancestral-brontosaurus") => Some("Ancestral Brontosaurus"),
        (Locale::PtBr, "tyrannosaurus-rex") => Some("Tiranossauro Rex"),
        (Locale::EnUs, "tyrannosaurus-rex") => Some("Tyrannosaurus Rex"),
        (Locale::PtBr, "irritator") => Some("Irritator"),
        (Locale::EnUs, "irritator") => Some("Irritator"),
        (Locale::PtBr, "irritator-alpha") => Some("Irritator Alfa"),
        (Locale::EnUs, "irritator-alpha") => Some("Alpha Irritator"),
        (Locale::PtBr, "megatherium") => Some("Megatério"),
        (Locale::EnUs, "megatherium") => Some("Megatherium"),
        (Locale::PtBr, "megatherium-alpha") => Some("Megatério Alfa"),
        (Locale::EnUs, "megatherium-alpha") => Some("Alpha Megatherium"),
        // ADR-0042 Prehistoric Wildlife.
        (Locale::PtBr, "gasparinisaura") => Some("Gasparinissaura"),
        (Locale::EnUs, "gasparinisaura") => Some("Gasparinisaura"),
        (Locale::PtBr, "jakapil") => Some("Jakapil"),
        (Locale::EnUs, "jakapil") => Some("Jakapil"),
        (Locale::PtBr, "buitreraptor") => Some("Buitreraptor"),
        (Locale::EnUs, "buitreraptor") => Some("Buitreraptor"),
        (Locale::PtBr, "mussaurus") => Some("Mussauro"),
        (Locale::EnUs, "mussaurus") => Some("Mussaurus"),
        (Locale::PtBr, "bauruemys") => Some("Bauruemys"),
        (Locale::EnUs, "bauruemys") => Some("Bauruemys"),
        (Locale::PtBr, "campinasuchus") => Some("Campinasuco"),
        (Locale::EnUs, "campinasuchus") => Some("Campinasuchus"),
        (Locale::PtBr, "austroraptor") => Some("Austroraptor"),
        (Locale::EnUs, "austroraptor") => Some("Austroraptor"),
        (Locale::PtBr, "stegouros") => Some("Estegouros"),
        (Locale::EnUs, "stegouros") => Some("Stegouros"),
        (Locale::PtBr, "secernosaurus") => Some("Secernossauro"),
        (Locale::EnUs, "secernosaurus") => Some("Secernosaurus"),
        (Locale::PtBr, "aucasaurus") => Some("Aucassauro"),
        (Locale::EnUs, "aucasaurus") => Some("Aucasaurus"),
        (Locale::PtBr, "aucasaurus-alpha") => Some("Aucassauro Alfa"),
        (Locale::EnUs, "aucasaurus-alpha") => Some("Alpha Aucasaurus"),
        // ADR-0066 Mounted Bandit NPCs (3 organizations + Alpha leaders).
        (Locale::PtBr, "bandit-raider") => Some("Bandido Saqueador"),
        (Locale::EnUs, "bandit-raider") => Some("Bandit Raider"),
        (Locale::PtBr, "bandit-raider-alpha") => Some("Chefe Saqueador Alfa"),
        (Locale::EnUs, "bandit-raider-alpha") => Some("Alpha Bandit Raider"),
        (Locale::PtBr, "bandit-pillager") => Some("Bandido Pilhador"),
        (Locale::EnUs, "bandit-pillager") => Some("Bandit Pillager"),
        (Locale::PtBr, "bandit-pillager-alpha") => Some("Chefe Pilhador Alfa"),
        (Locale::EnUs, "bandit-pillager-alpha") => Some("Alpha Bandit Pillager"),
        (Locale::PtBr, "bandit-marauder") => Some("Bandido Salteador"),
        (Locale::EnUs, "bandit-marauder") => Some("Bandit Marauder"),
        (Locale::PtBr, "bandit-marauder-alpha") => Some("Senhor Salteador Alfa"),
        (Locale::EnUs, "bandit-marauder-alpha") => Some("Alpha Bandit Marauder"),
        (Locale::PtBr, "quest_oxbow_survey") => Some("Expedição à Lagoa"),
        (Locale::EnUs, "quest_oxbow_survey") => Some("Oxbow Survey"),
        (Locale::PtBr, "quest_fossil_watch") => Some("Vigília dos Fósseis"),
        (Locale::EnUs, "quest_fossil_watch") => Some("Fossil Watch"),
        (Locale::PtBr, "starter-mount") => Some("Raptor da Floresta"),
        (Locale::PtBr, "starter-mount-adult") => Some("Raptor Adulto"),
        (Locale::PtBr, "starter-mount-alpha") => Some("Raptor Alfa"),
        (Locale::PtBr, "forest-creature") => Some("Criatura da Floresta"),
        (Locale::PtBr, "capybara") => Some("Capivara"),
        (Locale::PtBr, "capybara-juvenile") => Some("Capivara Jovem"),
        (Locale::PtBr, "capybara-elder") => Some("Capivara Anciã"),
        (Locale::PtBr, "toxodon") => Some("Toxodonte"),
        (Locale::PtBr, "terror-bird") => Some("Ave do Terror"),
        (Locale::PtBr, "terror-bird-alpha") => Some("Ave do Terror Alfa"),
        (Locale::PtBr, "toxodon-ancestral") => Some("Toxodonte Ancestral"),
        (Locale::PtBr, "carnotaurus-forest") => Some("Carnotauro Verde"),
        (Locale::PtBr, "carnotaurus-crimson") => Some("Carnotauro Carmesim"),
        (Locale::PtBr, "carnotaurus-obsidian") => Some("Carnotauro Obsidiana"),
        (Locale::PtBr, "ankylosaurus-moss") => Some("Anquilossauro Musgo"),
        (Locale::PtBr, "ankylosaurus-iron") => Some("Anquilossauro Ferro"),
        (Locale::PtBr, "ankylosaurus-ember") => Some("Anquilossauro Brasa"),
        (Locale::PtBr, "parasaurolophus") => Some("Parasaurolophus"),
        (Locale::PtBr, "parasaurolophus-adult") => Some("Parasaurolophus Adulto"),
        (Locale::PtBr, "parasaurolophus-alpha") => Some("Parasaurolophus Alfa"),
        (Locale::PtBr, "triceratops") => Some("Triceratops"),
        (Locale::PtBr, "triceratops-adult") => Some("Triceratops Adulto"),
        (Locale::PtBr, "triceratops-alpha") => Some("Triceratops Alfa"),
        (Locale::PtBr, "tyrannosaurus-mount") => Some("Tiranossauro Rex"),
        (Locale::PtBr, "tyrannosaurus-forest") => Some("T. Rex da Floresta"),
        (Locale::PtBr, "tyrannosaurus-russet") => Some("T. Rex Ruivo"),
        (Locale::PtBr, "tyrannosaurus-obsidian") => Some("T. Rex Obsidiana"),
        (Locale::PtBr, "brontosaurus-mount") => Some("Brontossauro"),
        (Locale::PtBr, "brontosaurus-fern") => Some("Brontossauro Samambaia"),
        (Locale::PtBr, "brontosaurus-clay") => Some("Brontossauro Argila"),
        (Locale::PtBr, "brontosaurus-stoneback") => Some("Brontossauro Dorso de Pedra"),
        (Locale::EnUs, "starter-mount") => Some("Forest Raptor"),
        (Locale::EnUs, "starter-mount-adult") => Some("Adult Raptor"),
        (Locale::EnUs, "starter-mount-alpha") => Some("Alpha Raptor"),
        (Locale::EnUs, "forest-creature") => Some("Forest Predator"),
        (Locale::EnUs, "capybara") => Some("Capybara"),
        (Locale::EnUs, "capybara-juvenile") => Some("Young Capybara"),
        (Locale::EnUs, "capybara-elder") => Some("Elder Capybara"),
        (Locale::EnUs, "toxodon") => Some("Toxodon"),
        (Locale::EnUs, "terror-bird") => Some("Terror Bird"),
        (Locale::EnUs, "terror-bird-alpha") => Some("Alpha Terror Bird"),
        (Locale::EnUs, "toxodon-ancestral") => Some("Ancestral Toxodon"),
        (Locale::EnUs, "carnotaurus-forest") => Some("Forest Carnotaurus"),
        (Locale::EnUs, "carnotaurus-crimson") => Some("Crimson Carnotaurus"),
        (Locale::EnUs, "carnotaurus-obsidian") => Some("Obsidian Carnotaurus"),
        (Locale::EnUs, "ankylosaurus-moss") => Some("Moss Ankylosaurus"),
        (Locale::EnUs, "ankylosaurus-iron") => Some("Iron Ankylosaurus"),
        (Locale::EnUs, "ankylosaurus-ember") => Some("Ember Ankylosaurus"),
        (Locale::EnUs, "parasaurolophus") => Some("Parasaurolophus"),
        (Locale::EnUs, "parasaurolophus-adult") => Some("Adult Parasaurolophus"),
        (Locale::EnUs, "parasaurolophus-alpha") => Some("Alpha Parasaurolophus"),
        (Locale::EnUs, "triceratops") => Some("Triceratops"),
        (Locale::EnUs, "triceratops-adult") => Some("Adult Triceratops"),
        (Locale::EnUs, "triceratops-alpha") => Some("Alpha Triceratops"),
        (Locale::EnUs, "tyrannosaurus-mount") => Some("Tyrannosaurus Rex"),
        (Locale::EnUs, "tyrannosaurus-forest") => Some("Forest T. Rex"),
        (Locale::EnUs, "tyrannosaurus-russet") => Some("Russet T. Rex"),
        (Locale::EnUs, "tyrannosaurus-obsidian") => Some("Obsidian T. Rex"),
        (Locale::EnUs, "brontosaurus-mount") => Some("Brontosaurus"),
        (Locale::EnUs, "brontosaurus-fern") => Some("Fern Brontosaurus"),
        (Locale::EnUs, "brontosaurus-clay") => Some("Clay Brontosaurus"),
        (Locale::EnUs, "brontosaurus-stoneback") => Some("Stoneback Brontosaurus"),
        _ => frontier_fauna::display_name(locale, key)
            .or_else(|| creature_expansion::display_name(locale, key)),
    };
    if let Some(name) = translated {
        return name.to_owned();
    }
    let words = key.replace('-', " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

pub fn weapon_name(locale: Locale, id: u8) -> &'static str {
    match (locale, id) {
        (Locale::PtBr, tbg_world_core::NO_WEAPON) => "Desarmado",
        (Locale::EnUs, tbg_world_core::NO_WEAPON) => "Unarmed",
        (Locale::PtBr, 0) | (Locale::EnUs, 0) => "Besta Tupi",
        (Locale::PtBr, 1) => "Bacamarte de Sílex",
        (Locale::EnUs, 1) => "Flintlock Blunderbuss",
        (Locale::PtBr, 2) => "Carabina de Explorador",
        (Locale::EnUs, 2) => "Explorer Carbine",
        (Locale::PtBr, 3) => "Pistola de Sílex Dupla",
        (Locale::EnUs, 3) => "Twin-Barrel Flintlock",
        (Locale::PtBr, 4) => "Arco Longo de Ipê",
        (Locale::EnUs, 4) => "Ipê Warbow",
        (Locale::PtBr, 5) => "Mosquete Caçador de Alfa",
        (Locale::EnUs, 5) => "Alpha Hunter Musket",
        (Locale::PtBr, 6) => "Arco de Explorador",
        (Locale::EnUs, 6) => "Explorer's Bow",
        (Locale::PtBr, 7) => "Besta de Aprendiz",
        (Locale::EnUs, 7) => "Apprentice Crossbow",
        (Locale::PtBr, 8) => "Bacamarte de Aprendiz",
        (Locale::EnUs, 8) => "Apprentice Blunderbuss",
        (Locale::PtBr, _) => "Arma",
        (Locale::EnUs, _) => "Weapon",
    }
}

pub fn short_weapon_name(locale: Locale, id: u8) -> &'static str {
    match (locale, id) {
        (Locale::PtBr, 0) | (Locale::EnUs, 0) => "Besta Tupi",
        (Locale::PtBr, 1) => "Bacamarte",
        (Locale::EnUs, 1) => "Blunderbuss",
        (Locale::PtBr, 2) => "Carabina",
        (Locale::EnUs, 2) => "Carbine",
        (Locale::PtBr, 3) => "Pistola",
        (Locale::EnUs, 3) => "Flintlock",
        (Locale::PtBr, 4) => "Arco de Ipê",
        (Locale::EnUs, 4) => "Warbow",
        (Locale::PtBr, 5) => "Mosquete",
        (Locale::EnUs, 5) => "Musket",
        (Locale::PtBr, 6) => "Arco",
        (Locale::EnUs, 6) => "Bow",
        (Locale::PtBr, 7) => "Besta Apr.",
        (Locale::EnUs, 7) => "Crossbow",
        (Locale::PtBr, 8) => "Bacamarte Apr.",
        (Locale::EnUs, 8) => "Blunderbuss",
        (Locale::PtBr, _) => "Arma",
        (Locale::EnUs, _) => "Weapon",
    }
}

pub fn bag_name(locale: Locale, id: u8) -> &'static str {
    match id {
        0 => tr(locale, TextKey::BagTitleHunter),
        _ => tr(locale, TextKey::BagTitleExplorer),
    }
}

pub fn form_name(locale: Locale, index: usize) -> &'static str {
    let key = match index {
        0 => TextKey::FormJuvenile,
        1 => TextKey::FormAdult,
        2 => TextKey::FormAlpha,
        _ => TextKey::FormElder,
    };
    tr(locale, key)
}

#[allow(dead_code)]
pub fn compass_dirs(locale: Locale) -> [&'static str; 8] {
    match locale {
        Locale::PtBr => ["L", "SE", "S", "SO", "O", "NO", "N", "NE"],
        Locale::EnUs => ["E", "SE", "S", "SW", "W", "NW", "N", "NE"],
    }
}

pub fn short_species_label<'a>(locale: Locale, key: &'a str) -> &'a str {
    match (locale, key) {
        (Locale::PtBr, "ancestral-brontosaurus") => "Brontossauro Ancestral",
        (Locale::EnUs, "ancestral-brontosaurus") => "Ancestral Brontosaurus",
        (Locale::PtBr, "tyrannosaurus-rex") => "Tiranossauro Rex",
        (Locale::EnUs, "tyrannosaurus-rex") => "Tyrannosaurus Rex",
        (Locale::PtBr, "irritator") => "Irritator",
        (Locale::EnUs, "irritator") => "Irritator",
        (Locale::PtBr, "irritator-alpha") => "Irritator Alfa",
        (Locale::EnUs, "irritator-alpha") => "Alpha Irritator",
        (Locale::PtBr, "megatherium") => "Megatério",
        (Locale::EnUs, "megatherium") => "Megatherium",
        (Locale::PtBr, "megatherium-alpha") => "Megatério Alfa",
        (Locale::EnUs, "megatherium-alpha") => "Alpha Megatherium",
        (Locale::PtBr, "gasparinisaura") => "Gasparini",
        (Locale::EnUs, "gasparinisaura") => "Gasparini",
        (Locale::PtBr, "jakapil") => "Jakapil",
        (Locale::EnUs, "jakapil") => "Jakapil",
        (Locale::PtBr, "buitreraptor") => "Buitreraptor",
        (Locale::EnUs, "buitreraptor") => "Buitreraptor",
        (Locale::PtBr, "mussaurus") => "Mussauro",
        (Locale::EnUs, "mussaurus") => "Mussaurus",
        (Locale::PtBr, "bauruemys") => "Bauruemys",
        (Locale::EnUs, "bauruemys") => "Bauruemys",
        (Locale::PtBr, "campinasuchus") => "Campinasuco",
        (Locale::EnUs, "campinasuchus") => "Campinasuchus",
        (Locale::PtBr, "austroraptor") => "Austroraptor",
        (Locale::EnUs, "austroraptor") => "Austroraptor",
        (Locale::PtBr, "stegouros") => "Estegouros",
        (Locale::EnUs, "stegouros") => "Stegouros",
        (Locale::PtBr, "secernosaurus") => "Secernossauro",
        (Locale::EnUs, "secernosaurus") => "Secernosaurus",
        (Locale::PtBr, "aucasaurus") => "Aucassauro",
        (Locale::EnUs, "aucasaurus") => "Aucasaurus",
        (Locale::PtBr, "aucasaurus-alpha") => "Aucas. Alfa",
        (Locale::EnUs, "aucasaurus-alpha") => "Alpha Aucas.",
        (Locale::PtBr, "bandit-raider") => "Saqueador",
        (Locale::EnUs, "bandit-raider") => "Raider",
        (Locale::PtBr, "bandit-raider-alpha") => "Saqueador Alfa",
        (Locale::EnUs, "bandit-raider-alpha") => "Alpha Raider",
        (Locale::PtBr, "bandit-pillager") => "Pilhador",
        (Locale::EnUs, "bandit-pillager") => "Pillager",
        (Locale::PtBr, "bandit-pillager-alpha") => "Pilhador Alfa",
        (Locale::EnUs, "bandit-pillager-alpha") => "Alpha Pillager",
        (Locale::PtBr, "bandit-marauder") => "Salteador",
        (Locale::EnUs, "bandit-marauder") => "Marauder",
        (Locale::PtBr, "bandit-marauder-alpha") => "Salteador Alfa",
        (Locale::EnUs, "bandit-marauder-alpha") => "Alpha Marauder",
        (Locale::PtBr, "capybara-juvenile") => "Capivara Jr.",
        (Locale::EnUs, "capybara-juvenile") => "Capybara Jr.",
        (Locale::PtBr, "capybara") => "Capivara",
        (Locale::EnUs, "capybara") => "Capybara",
        (Locale::PtBr, "capybara-elder") => "Capivara Anc.",
        (Locale::EnUs, "capybara-elder") => "Elder Capy",
        (Locale::PtBr, "toxodon") => "Toxodonte",
        (Locale::EnUs, "toxodon") => "Toxodon",
        (Locale::PtBr, "terror-bird") => "Ave do Terror",
        (Locale::PtBr, "terror-bird-alpha") => "Ave Alfa",
        (Locale::PtBr, "toxodon-ancestral") => "Tox. Ancestral",
        (Locale::EnUs, "terror-bird") => "Terror Bird",
        (Locale::EnUs, "terror-bird-alpha") => "Alpha Bird",
        (Locale::EnUs, "toxodon-ancestral") => "Anc. Toxodon",
        (Locale::PtBr, "forest-creature") => "Predador",
        (Locale::EnUs, "forest-creature") => "Predator",
        _ => frontier_fauna::short_label(locale, key)
            .or_else(|| creature_expansion::short_label(locale, key))
            .unwrap_or(key),
    }
}

pub fn weapon_role(locale: Locale, slot: u8) -> &'static str {
    let names = match locale {
        Locale::PtBr => [
            "Caça equilibrada",
            "Disparo amplo de curta distância",
            "Precisão em movimento",
            "Perseguição curta",
            "Caçada silenciosa",
            "Impacto de longo alcance",
            "Arco ágil de iniciante",
            "Virote firme de iniciante",
            "Tiro curto e pesado",
        ],
        Locale::EnUs => [
            "Balanced hunting",
            "Close-range spread",
            "Precision on the move",
            "Close pursuit",
            "Quiet hunting",
            "Long-range burst",
            "Nimble starter bow",
            "Steady starter bolt",
            "Short heavy blast",
        ],
    };
    names.get(usize::from(slot)).copied().unwrap_or("")
}
