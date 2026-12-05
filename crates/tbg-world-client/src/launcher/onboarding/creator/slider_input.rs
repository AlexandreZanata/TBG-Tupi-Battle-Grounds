//! Pointer drags and arrow keys on the creator's sliders, and the undo and redo shortcuts. Slider
//! edits change the draft without a redraw; [`super::refresh`] then moves the fills and readouts
//! in place.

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
use crate::launcher::{
    Choice,
    api::Requests,
    form::{Form, Page},
};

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
        if held.take().is_some() {
            // The drag is over: it was one history step however far it went.
            form.bypass_change_detection().onboarding.creator.seal();
        }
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
/// repeats at the system rate. Ctrl+Z undoes the last look change, Ctrl+Y or Ctrl+Shift+Z
/// redoes it, unless a text field has the keyboard.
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
    let shift = held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let control = held.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);
    let size = if shift { COARSE_STEP } else { 1 };
    let history = form.page == Page::OnboardExplorer && form.focus.is_none() && !requests.busy();
    for event in events.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        if control {
            let action = match event.key_code {
                KeyCode::KeyZ if shift => Action::Redo,
                KeyCode::KeyZ => Action::Undo,
                KeyCode::KeyY => Action::Redo,
                _ => continue,
            };
            if history {
                super::act(&mut form, action);
            }
            continue;
        }
        let Some(slider) = focused else {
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
