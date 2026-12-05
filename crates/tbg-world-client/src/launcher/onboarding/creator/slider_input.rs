//! Pointer drags and arrow keys on the creator's sliders. They edit the draft without a redraw;
//! [`super::refresh`] then moves the fills and readouts in place.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};
use tbg_world_core::appearance::SLIDER_MAX;

use super::{
    action::{Action, edit_slider},
    edit::Slider,
};
use crate::launcher::{Choice, api::Requests, form::Form};

/// Shift multiplies an arrow step by this.
const COARSE_STEP: i16 = 10;

/// A press on a track grabs its slider; while the button is held the value follows the
/// pointer across the track, even when the pointer leaves it.
pub(in crate::launcher) fn drag(
    window: Single<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    tracks: Query<(&Choice, &RelativeCursorPosition)>,
    requests: Res<Requests>,
    mut form: ResMut<Form>,
    mut held: Local<Option<Slider>>,
) {
    if !window.focused || requests.busy() || !mouse.pressed(MouseButton::Left) {
        *held = None;
        return;
    }
    if mouse.just_pressed(MouseButton::Left) {
        *held = tracks
            .iter()
            .find_map(|(choice, cursor)| hovered_track(*choice, cursor));
    }
    let Some(slider) = *held else {
        return;
    };
    let Some(at) = tracks
        .iter()
        .find(|(choice, _)| **choice == Choice::Creator(Action::Track(slider)))
        .and_then(|(_, cursor)| cursor.normalized)
    else {
        return;
    };
    // `normalized` runs from -0.5 at the left edge to 0.5 at the right edge.
    let value = ((at.x + 0.5).clamp(0., 1.) * f32::from(SLIDER_MAX)).round() as u8;
    if form.onboarding.creator.slider(slider) != value {
        edit_slider(&mut form, |creator| creator.set_slider(slider, value));
    }
}

fn hovered_track(choice: Choice, cursor: &RelativeCursorPosition) -> Option<Slider> {
    match choice {
        Choice::Creator(Action::Track(slider)) if cursor.cursor_over() => Some(slider),
        _ => None,
    }
}

/// Left and Right step the keyboard-focused slider by 1, or by 10 with Shift; holding a key
/// repeats at the system rate.
pub(in crate::launcher) fn keys(
    mut events: MessageReader<KeyboardInput>,
    held: Res<ButtonInput<KeyCode>>,
    requests: Res<Requests>,
    mut form: ResMut<Form>,
) {
    let focused = match form.keyboard {
        Some(Choice::Creator(Action::Track(slider))) if !requests.busy() => Some(slider),
        _ => None,
    };
    let size = if held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        COARSE_STEP
    } else {
        1
    };
    for event in events.read() {
        let Some(slider) = focused.filter(|_| event.state == ButtonState::Pressed) else {
            continue;
        };
        let delta = match event.key_code {
            KeyCode::ArrowLeft => -size,
            KeyCode::ArrowRight => size,
            _ => continue,
        };
        edit_slider(&mut form, |creator| creator.step(slider, delta));
    }
}
