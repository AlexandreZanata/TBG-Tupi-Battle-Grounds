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
