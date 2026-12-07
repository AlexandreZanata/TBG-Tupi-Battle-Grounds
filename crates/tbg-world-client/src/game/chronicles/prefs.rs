//! Persisted Chronicles preferences (`ADR-0067` §7): the rebindable journal and trail keys, the
//! Ancestral Trail style, length and map overlay, and the HUD tracker toggle. Keys are chosen from
//! the keys no other control uses, so a rebinding can never steal a gameplay key.

use bevy::prelude::KeyCode;
use serde::{Deserialize, Serialize};

/// A key free of every other client control (`J`, `L`, `N`, `P`, `U` and the rest are taken).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotKey {
    #[default]
    T,
    X,
    Y,
    Z,
    F1,
    F2,
    F3,
    F4,
    F5,
    F7,
    F9,
    F12,
}

impl HotKey {
    pub const ALL: [Self; 12] = [
        Self::T,
        Self::X,
        Self::Y,
        Self::Z,
        Self::F1,
        Self::F2,
        Self::F3,
        Self::F4,
        Self::F5,
        Self::F7,
        Self::F9,
        Self::F12,
    ];

    pub fn code(self) -> KeyCode {
        match self {
            Self::T => KeyCode::KeyT,
            Self::X => KeyCode::KeyX,
            Self::Y => KeyCode::KeyY,
            Self::Z => KeyCode::KeyZ,
            Self::F1 => KeyCode::F1,
            Self::F2 => KeyCode::F2,
            Self::F3 => KeyCode::F3,
            Self::F4 => KeyCode::F4,
            Self::F5 => KeyCode::F5,
            Self::F7 => KeyCode::F7,
            Self::F9 => KeyCode::F9,
            Self::F12 => KeyCode::F12,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::T => "T",
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
            Self::F1 => "F1",
            Self::F2 => "F2",
            Self::F3 => "F3",
            Self::F4 => "F4",
            Self::F5 => "F5",
            Self::F7 => "F7",
            Self::F9 => "F9",
            Self::F12 => "F12",
        }
    }

    /// The next free key after this one, skipping the key `other` already holds.
    pub fn next(self, other: Self) -> Self {
        let at = Self::ALL.iter().position(|k| *k == self).unwrap_or(0);
        (1..=Self::ALL.len())
            .map(|step| Self::ALL[(at + step) % Self::ALL.len()])
            .find(|k| *k != other)
            .unwrap_or(self)
    }
}

/// How the Ancestral Trail is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrailMode {
    Off,
    Subtle,
    #[default]
    Bright,
}

impl TrailMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Subtle,
            Self::Subtle => Self::Bright,
            Self::Bright => Self::Off,
        }
    }
}

/// Trail lengths the settings cycle through, in metres.
pub const TRAIL_LENGTHS_M: [u16; 3] = [30, 60, 100];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChroniclePrefs {
    pub journal_key: HotKey,
    pub trail_key: HotKey,
    pub trail: TrailMode,
    /// The style the trail key restores after switching it off.
    pub trail_restore: TrailMode,
    pub trail_length_m: u16,
    pub trail_on_map: bool,
    pub tracker: bool,
}

impl Default for ChroniclePrefs {
    fn default() -> Self {
        Self {
            journal_key: HotKey::T,
            trail_key: HotKey::Y,
            trail: TrailMode::Bright,
            trail_restore: TrailMode::Bright,
            trail_length_m: 60,
            trail_on_map: true,
            tracker: true,
        }
    }
}

impl ChroniclePrefs {
    /// Repair a hand-edited or older file: distinct keys and a known length.
    pub fn clamp(&mut self) {
        if self.trail_key == self.journal_key {
            self.trail_key = self.trail_key.next(self.journal_key);
        }
        if !TRAIL_LENGTHS_M.contains(&self.trail_length_m) {
            self.trail_length_m = 60;
        }
        if self.trail_restore == TrailMode::Off {
            self.trail_restore = TrailMode::Bright;
        }
    }

    /// The trail key: off, or back to the last style shown.
    pub fn toggle_trail(&mut self) {
        if self.trail == TrailMode::Off {
            self.trail = self.trail_restore;
        } else {
            self.trail_restore = self.trail;
            self.trail = TrailMode::Off;
        }
    }

    pub fn next_length(&mut self) {
        let at = TRAIL_LENGTHS_M
            .iter()
            .position(|m| *m == self.trail_length_m)
            .unwrap_or(1);
        self.trail_length_m = TRAIL_LENGTHS_M[(at + 1) % TRAIL_LENGTHS_M.len()];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key some other control already reads in play (audited for ADR-0067 §7).
    const TAKEN: [KeyCode; 31] = [
        KeyCode::KeyW,
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::F6,
        KeyCode::F8,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::Escape,
        KeyCode::Enter,
        KeyCode::Tab,
    ];

    #[test]
    fn adr0067_chronicle_keys_never_take_a_gameplay_key() {
        for key in HotKey::ALL {
            assert!(!TAKEN.contains(&key.code()), "{key:?} is taken");
        }
        let defaults = ChroniclePrefs::default();
        assert_eq!(defaults.journal_key.code(), KeyCode::KeyT);
        assert_ne!(defaults.journal_key, defaults.trail_key);
    }

    #[test]
    fn adr0067_rebinding_cycles_free_keys_and_keeps_them_distinct() {
        assert_eq!(HotKey::T.next(HotKey::Y), HotKey::X);
        assert_eq!(HotKey::X.next(HotKey::Y), HotKey::Z);
        assert_eq!(HotKey::F12.next(HotKey::T), HotKey::X);
        let mut prefs = ChroniclePrefs {
            trail_key: HotKey::T,
            trail_length_m: 7,
            ..ChroniclePrefs::default()
        };
        prefs.clamp();
        assert_ne!(prefs.trail_key, prefs.journal_key);
        assert_eq!(prefs.trail_length_m, 60);
    }

    #[test]
    fn adr0067_trail_key_restores_the_last_style() {
        let mut prefs = ChroniclePrefs {
            trail: TrailMode::Subtle,
            ..ChroniclePrefs::default()
        };
        prefs.toggle_trail();
        assert_eq!(prefs.trail, TrailMode::Off);
        prefs.toggle_trail();
        assert_eq!(prefs.trail, TrailMode::Subtle);
        prefs.next_length();
        assert_eq!(prefs.trail_length_m, 100);
    }
}
