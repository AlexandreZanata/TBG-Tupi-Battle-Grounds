//! Native window preferences and cooperative frame pacing for the online client.

use bevy::{
    prelude::*,
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayPreferences {
    pub fullscreen: bool,
    pub vsync: Vsync,
    pub frame_limit: FrameLimit,
    pub background_saver: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Vsync {
    #[default]
    On,
    Off,
}

impl DisplayPreferences {
    pub(crate) fn present_mode(self) -> PresentMode {
        match self.vsync {
            Vsync::On => PresentMode::Fifo,
            Vsync::Off => PresentMode::AutoNoVsync,
        }
    }

    pub(crate) fn window_mode(self) -> WindowMode {
        if self.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        }
    }

    fn cap(self, focused: bool) -> Option<u16> {
        if self.background_saver && !focused {
            Some(self.frame_limit.fps().unwrap_or(30).min(30))
        } else {
            self.frame_limit.fps()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum FrameLimit {
    #[default]
    Unlimited,
    Fps30,
    Fps60,
    Fps90,
    Fps120,
    Fps144,
    Fps165,
    Fps240,
}

impl FrameLimit {
    const VALUES: [Self; 8] = [
        Self::Unlimited,
        Self::Fps30,
        Self::Fps60,
        Self::Fps90,
        Self::Fps120,
        Self::Fps144,
        Self::Fps165,
        Self::Fps240,
    ];

    pub(crate) fn next(self) -> Self {
        Self::VALUES[(self as usize + 1) % Self::VALUES.len()]
    }

    pub(crate) fn fps(self) -> Option<u16> {
        match self {
            Self::Unlimited => None,
            Self::Fps30 => Some(30),
            Self::Fps60 => Some(60),
            Self::Fps90 => Some(90),
            Self::Fps120 => Some(120),
            Self::Fps144 => Some(144),
            Self::Fps165 => Some(165),
            Self::Fps240 => Some(240),
        }
    }
}

#[derive(Resource)]
pub(crate) struct DisplayRuntime {
    /// Benchmark clients must ignore saved VSync and frame limits for comparable samples.
    pub uncapped_capture: bool,
}

pub(crate) fn apply_preferences(
    keys: Res<ButtonInput<KeyCode>>,
    runtime: Res<DisplayRuntime>,
    mut settings: ResMut<crate::game::settings::SettingsState>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut applied: Local<Option<DisplayPreferences>>,
) {
    if runtime.uncapped_capture {
        return;
    }
    if window.focused && keys.just_pressed(KeyCode::F11) {
        // Entering fullscreen is a trial; only a kept or windowed mode is persisted.
        let wanted = !settings.display.fullscreen;
        settings.set_fullscreen(wanted);
        crate::game::settings::storage::save(&settings);
    }
    if *applied != Some(settings.display) {
        if applied.is_none_or(|current| current.vsync != settings.display.vsync) {
            window.present_mode = settings.display.present_mode();
        }
        if applied.is_none_or(|current| current.fullscreen != settings.display.fullscreen) {
            window.mode = settings.display.window_mode();
        }
        *applied = Some(settings.display);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn pace_frame(
    runtime: Res<DisplayRuntime>,
    settings: Res<crate::game::settings::SettingsState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut last: Local<Option<std::time::Instant>>,
) {
    use std::time::{Duration, Instant};

    let Some(fps) = (!runtime.uncapped_capture)
        .then(|| settings.display.cap(window.focused))
        .flatten()
    else {
        *last = None;
        return;
    };
    if let Some(previous) = *last {
        let interval = Duration::from_secs_f64(1.0 / f64::from(fps));
        let remaining = interval.saturating_sub(previous.elapsed());
        if !remaining.is_zero() {
            std::thread::sleep(remaining);
        }
    }
    // Using the wake time avoids bursts of catch-up frames after a hitch.
    *last = Some(Instant::now());
}

pub fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    if !window.focused || !keys.just_pressed(KeyCode::F11) {
        return;
    }
    window.mode = match window.mode {
        WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        _ => WindowMode::Windowed,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_caps_preserve_the_foreground_choice() {
        let prefs = DisplayPreferences {
            frame_limit: FrameLimit::Fps120,
            background_saver: true,
            ..default()
        };
        assert_eq!(prefs.cap(true), Some(120));
        assert_eq!(prefs.cap(false), Some(30));
        assert_eq!(FrameLimit::Fps240.next(), FrameLimit::Unlimited);
    }
}
