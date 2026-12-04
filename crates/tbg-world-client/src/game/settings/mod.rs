//! Persistent player settings resource covering display/voice locale and audio mixer buses.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::i18n::{LanguagePreference, Locale};

pub(in crate::game) mod audio;
mod copy;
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
    pub muted: bool,
    pub periodic_barks: bool,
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
            passage_energy: true,
            camera: Default::default(),
            camera_control: 0,
            section: panel::Section::default(),
            map_button: MapButton::default(),
            master_volume: 0.85,
            ambient_volume: 0.65,
            sfx_volume: 0.90,
            voice_volume: 0.95,
            muted: false,
            periodic_barks: true,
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

    pub fn clamp_all(&mut self) {
        self.camera.clamp();
        self.master_volume = sanitize(self.master_volume, 0.85);
        self.ambient_volume = sanitize(self.ambient_volume, 0.65);
        self.sfx_volume = sanitize(self.sfx_volume, 0.90);
        self.voice_volume = sanitize(self.voice_volume, 0.95);
    }
}

fn sanitize(val: f32, fallback: f32) -> f32 {
    if val.is_finite() {
        val.clamp(0.0, 1.0)
    } else {
        fallback
    }
}
