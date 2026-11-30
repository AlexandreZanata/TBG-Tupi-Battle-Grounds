//! Shared window controls for every desktop mode: F11 toggles borderless fullscreen.
//!
//! Fullscreen lets the compositor scan the game out directly, so a tiling
//! layout cannot resize or throttle the window (PERF goal: 120 FPS stable).

use bevy::{
    prelude::*,
    window::{MonitorSelection, PrimaryWindow, WindowMode},
};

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
