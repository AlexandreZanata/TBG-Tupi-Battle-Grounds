//! Sample the same movement keys for all desktop targets.

use bevy::prelude::*;

pub(crate) fn direction(keys: &ButtonInput<KeyCode>, focused: bool) -> (i8, i8) {
    if !focused {
        return (0, 0);
    }
    let x = i8::from(keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]))
        - i8::from(keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]));
    let z = i8::from(keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]))
        - i8::from(keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]));
    (x, z)
}

/// Holding either Ctrl key asks the carrying body to run (ADR-0062).
/// Shift remains reserved for PvP target selection.
pub(crate) fn running(keys: &ButtonInput<KeyCode>, focused: bool) -> bool {
    focused && keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
}
