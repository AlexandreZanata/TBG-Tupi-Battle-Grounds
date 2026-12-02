//! Select, preview and persist the local explorer's cosmetic appearance.

mod catalog;
mod layout;
mod mesh_lod;

use super::{
    hud::ControlsHelpOpen, hunter_bag::HunterBagState, map, settings, stable::StableUiState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
pub(in crate::game) use catalog::{entries, selected};

#[derive(Component)]
pub(in crate::game) struct RosterToggle;

#[derive(Resource, Default)]
pub(in crate::game) struct RosterState {
    pub open: bool,
    pub consumed: bool,
    choice: usize,
    mounted: bool,
}

pub(in crate::game) struct RosterPlugin;
impl Plugin for RosterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RosterState>()
            .add_systems(Startup, layout::setup)
            .add_systems(Update, input.before(map::input))
            .add_systems(Update, mesh_lod::select)
            .add_systems(Update, layout::update.after(input));
    }
}

#[allow(clippy::too_many_arguments)]
fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    map: Res<map::TacticalMap>,
    mut state: ResMut<RosterState>,
    mut settings: ResMut<settings::SettingsState>,
    mut bag: ResMut<HunterBagState>,
    mut stable: ResMut<StableUiState>,
    mut help: ResMut<ControlsHelpOpen>,
    buttons: Query<(&layout::Action, &RelativeCursorPosition)>,
    toggle: Query<&RelativeCursorPosition, With<RosterToggle>>,
) {
    state.consumed = false;
    if map.open {
        return;
    }
    let click = mouse.just_pressed(MouseButton::Left);
    if keys.just_pressed(KeyCode::KeyJ) || click && toggle.iter().any(|c| c.cursor_over()) {
        state.open = !state.open;
        state.consumed = true;
        if state.open {
            state.choice = entries()
                .iter()
                .position(|look| look.id == settings.appearance)
                .unwrap_or(0);
            bag.open = false;
            stable.open = false;
            settings.open = false;
            help.0 = false;
        }
        return;
    }
    if !state.open {
        return;
    }
    let action = if keys.just_pressed(KeyCode::Escape) {
        Some(layout::Action::Close)
    } else if keys.just_pressed(KeyCode::Enter) {
        Some(layout::Action::Equip)
    } else if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowUp) {
        Some(layout::Action::Select(
            (state.choice + entries().len() - 1) % entries().len(),
        ))
    } else if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::ArrowDown) {
        Some(layout::Action::Select((state.choice + 1) % entries().len()))
    } else if keys.just_pressed(KeyCode::Tab) {
        Some(layout::Action::Mounted(!state.mounted))
    } else if click {
        buttons
            .iter()
            .find(|(_, c)| c.cursor_over())
            .map(|(action, _)| *action)
    } else {
        None
    };
    match action {
        Some(layout::Action::Close) => state.open = false,
        Some(layout::Action::Select(choice)) => state.choice = choice,
        Some(layout::Action::Mounted(mounted)) => state.mounted = mounted,
        Some(layout::Action::Equip) => {
            settings.appearance.clone_from(&entries()[state.choice].id);
            settings::storage::save(&settings);
            state.open = false;
        }
        None => return,
    }
    state.consumed = true;
}
