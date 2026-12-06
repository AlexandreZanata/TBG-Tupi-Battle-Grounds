//! Opening, closing and pointer input of the Settings modal, whether or not it is in the tree.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};

use super::{
    SettingsState,
    panel::{PointerChoice, SettingsToggleButton, activate, over},
};
use crate::game::{hud::selector::Choice, map::WorldInput};

type Hit = (
    &'static RelativeCursorPosition,
    &'static InheritedVisibility,
    &'static ComputedNode,
);

/// Runs before `lifecycle::sync`, so the press that opens the modal also spawns it this frame.
pub(in crate::game) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    world: WorldInput,
    mut settings: ResMut<SettingsState>,
    toggles: Query<Hit, With<SettingsToggleButton>>,
    buttons: Query<(&Choice, Hit), With<PointerChoice>>,
) {
    if !world.enabled() || !window.focused {
        return;
    }
    if keys.just_pressed(KeyCode::KeyO) {
        settings.open = !settings.open;
    }
    if keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyB, KeyCode::KeyG]) && settings.open {
        settings.open = false;
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    if toggles
        .iter()
        .any(|(cursor, visibility, node)| over(cursor, visibility, node))
    {
        settings.open = !settings.open;
    } else if settings.open
        && let Some((choice, _)) = buttons.iter().find(|(choice, (cursor, visibility, node))| {
            settings.section.accepts(**choice) && over(cursor, visibility, node)
        })
    {
        activate(&mut settings, *choice);
    }
}
