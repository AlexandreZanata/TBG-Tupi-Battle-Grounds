//! Persistent player settings resource covering display/voice locale and audio mixer buses.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::i18n::{LanguagePreference, Locale};

pub(in crate::game) mod audio;
pub mod calibrate;
mod copy;
pub mod graphics;
pub mod hardware;
mod input;
mod lifecycle;
pub mod panel;
pub mod quality;
pub mod storage;
#[cfg(test)]
mod tests;
mod view;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapButton {
    #[default]
    Both,
    Left,
    Right,
}

/// Player preferences persisted across sessions.
#[derive(Clone, Debug, PartialEq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsState {
    pub language: LanguagePreference,
    pub appearance: String,
    pub detail: quality::Detail,
    /// `Some(false)` once the player picks a profile; otherwise `detail` follows the hardware.
    /// Files written before this field stored `High` only as the default, so `from_json_str`
    /// keeps any other stored profile as the player's own choice.
    #[serde(default)]
    pub detail_auto: Option<bool>,
    /// Renderer the automatic profile was chosen for; another renderer chooses again.
    pub auto_adapter: String,
    /// Profile the hardware suggests, offered when the player returns to automatic.
    #[serde(skip)]
    pub recommended_detail: quality::Detail,
    pub passage_energy: bool,
    pub camera: super::camera_mode::CameraPreferences,
    #[serde(skip)]
    pub camera_control: usize,
    #[serde(skip)]
    pub(in crate::game) section: panel::Section,
    pub map_button: MapButton,
    pub master_volume: f32,
    pub ambient_volume: f32,
    pub sfx_volume: f32,
    pub voice_volume: f32,
    pub dialogue_volume: f32,
    pub dialogue_captions: bool,
    pub muted: bool,
    pub periodic_barks: bool,
    /// ADR-0067: journal and trail keys, the Ancestral Trail and the HUD tracker.
    pub chronicles: crate::game::chronicles::ChroniclePrefs,
    #[serde(skip)]
    pub open: bool,
    /// Incremented whenever the user explicitly changes active locale inside Settings.
    #[serde(skip)]
    pub locale_changed_seq: u32,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            language: LanguagePreference::Auto,
            appearance: "human_base".into(),
            detail: quality::Detail::default(),
            detail_auto: Some(true),
            auto_adapter: String::new(),
            recommended_detail: quality::Detail::default(),
            passage_energy: true,
            camera: Default::default(),
            camera_control: 0,
            section: panel::Section::default(),
            map_button: MapButton::default(),
            master_volume: 0.85,
            ambient_volume: 0.65,
            sfx_volume: 0.90,
            voice_volume: 0.95,
            dialogue_volume: 0.95,
            dialogue_captions: true,
            muted: false,
            periodic_barks: true,
            chronicles: Default::default(),
            open: false,
            locale_changed_seq: 0,
        }
    }
}

impl SettingsState {
    /// Active resolved language (`pt-BR` or `en-US`).
    pub fn active_locale(&self) -> Locale {
        self.language.resolve()
    }

    /// Parse JSON safely, clamping volume sliders `[0.0, 1.0]` and falling back to defaults on corruption.
    pub fn from_json_str(raw: &str) -> Self {
        let mut parsed: Self = serde_json::from_str(raw).unwrap_or_default();
        parsed.clamp_all();
        parsed
            .detail_auto
            .get_or_insert(parsed.detail == quality::Detail::High);
        parsed.appearance = super::roster::selected(&parsed.appearance).id.clone();
        parsed.open = false;
        parsed.locale_changed_seq = 0;
        parsed
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn updates_visible(&self) -> bool {
        self.open && self.section == panel::Section::General
    }

    pub(in crate::game) fn persist(&mut self, previous: Locale) {
        self.clamp_all();
        if self.active_locale() != previous {
            self.locale_changed_seq = self.locale_changed_seq.wrapping_add(1);
        }
        storage::save(self);
    }

    /// Whether the graphics profile follows the hardware rather than the player's choice.
    pub fn follows_hardware(&self) -> bool {
        self.detail_auto != Some(false)
    }

    /// A profile card: the player's choice, kept until they pick Automatic again.
    pub(in crate::game) fn choose_detail(&mut self, detail: quality::Detail) {
        self.detail_auto = Some(false);
        self.detail = detail;
    }

    /// The Automatic card: the profile the hardware suggests, asked afresh.
    pub(in crate::game) fn follow_hardware(&mut self) {
        self.detail_auto = Some(true);
        self.detail = self.recommended_detail;
    }

    pub fn clamp_all(&mut self) {
        self.camera.clamp();
        self.chronicles.clamp();
        self.master_volume = sanitize(self.master_volume, 0.85);
        self.ambient_volume = sanitize(self.ambient_volume, 0.65);
        self.sfx_volume = sanitize(self.sfx_volume, 0.90);
        self.voice_volume = sanitize(self.voice_volume, 0.95);
        self.dialogue_volume = sanitize(self.dialogue_volume, 0.95);
    }
}

fn sanitize(val: f32, fallback: f32) -> f32 {
    if val.is_finite() {
        val.clamp(0.0, 1.0)
    } else {
        fallback
    }
}
