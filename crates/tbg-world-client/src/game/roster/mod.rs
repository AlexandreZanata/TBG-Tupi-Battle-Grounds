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
    requested: Option<u8>,
    mounted: bool,
}

pub(in crate::game) struct RosterPlugin;
impl Plugin for RosterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RosterState>()
            .add_systems(Startup, layout::setup)
            .add_systems(Update, input.before(map::input))
            .add_systems(Update, dispatch.after(input))
            .add_systems(Update, remember_confirmed_appearance)
            .add_systems(Update, (mesh_lod::select, mesh_lod::titans))
            .add_systems(
                Update,
                (super::titan_skins::bind, super::titan_skins::apply).chain(),
            )
            .add_systems(Update, layout::update.after(input));
    }
}

#[allow(clippy::too_many_arguments)]
fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    map: Res<map::TacticalMap>,
    frame: Res<super::GameFrame>,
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
            let current = frame.entities.iter().find(|row| row.local).map_or_else(
                || selected(&settings.appearance),
                |row| visible(row.appearance, true, &settings),
            );
            state.choice = entries()
                .iter()
                .position(|look| look.id == current.id)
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
            let local = frame.entities.iter().find(|row| row.local);
            state.requested = local.and_then(|_| u8::try_from(state.choice).ok());
            if frame
                .entities
                .iter()
                .find(|row| row.local)
                .is_none_or(|row| uses_preference(row.appearance))
            {
                settings.appearance.clone_from(&entries()[state.choice].id);
                settings::storage::save(&settings);
            }
            state.open = false;
        }
        None => return,
    }
    state.consumed = true;
}

/// Keep the next launcher portrait in step with the last server-confirmed local explorer.
fn remember_confirmed_appearance(
    frame: Res<super::GameFrame>,
    mut settings: ResMut<settings::SettingsState>,
) {
    let Some(row) = frame.entities.iter().find(|row| row.local) else {
        return;
    };
    if uses_preference(row.appearance) {
        return;
    }
    if let Some(look) = entries().get(usize::from(row.appearance))
        && settings.appearance != look.id
    {
        settings.appearance.clone_from(&look.id);
        settings::storage::save(&settings);
    }
}

/// ADR-0047: the recipe a row's explorer wears when the row shows the custom look and the
/// authority has sent that recipe. Until it arrives the row shows the first roster human.
pub(in crate::game) fn custom_look(
    raw: u8,
    recipe: Option<(u32, tbg_world_core::CharacterAppearance)>,
) -> Option<tbg_world_core::CharacterAppearance> {
    is_custom(raw).then_some(recipe?.1)
}

/// ADR-0056: the recipe that reproduces a roster look on the parametric body, which a dressed
/// roster explorer wears; `None` when the look has no preset.
pub(in crate::game) fn dressed_look(
    raw: u8,
    local: bool,
    settings: &settings::SettingsState,
) -> Option<tbg_world_core::CharacterAppearance> {
    let creator = crate::appearance::catalog::catalog();
    let preset = creator.legacy_preset(&visible(raw, local, settings).id)?;
    Some(creator.preset(preset))
}

/// Whether a row's appearance byte says its look comes from an appearance notice.
pub(in crate::game) fn is_custom(raw: u8) -> bool {
    raw & !tbg_world_protocol::LOCAL_APPEARANCE_PREFERENCE == tbg_world_protocol::APPEARANCE_CUSTOM
}

pub(in crate::game) fn uses_preference(raw: u8) -> bool {
    raw & tbg_world_protocol::LOCAL_APPEARANCE_PREFERENCE != 0
}

pub(in crate::game) fn visible(
    raw: u8,
    local: bool,
    settings: &settings::SettingsState,
) -> &'static catalog::Appearance {
    let ordinal = raw & !tbg_world_protocol::LOCAL_APPEARANCE_PREFERENCE;
    // A custom look never falls back to the local roster preference.
    if local && uses_preference(raw) && ordinal != tbg_world_protocol::APPEARANCE_CUSTOM {
        return selected(&settings.appearance);
    }
    entries()
        .get(usize::from(
            raw & !tbg_world_protocol::LOCAL_APPEARANCE_PREFERENCE,
        ))
        .unwrap_or(&entries()[0])
}
fn dispatch(
    mut state: ResMut<RosterState>,
    mut session: ResMut<super::Session>,
    mut link: NonSendMut<super::Link>,
    catalog: Res<super::GameCatalog>,
) {
    let Some(ordinal) = state.requested else {
        return;
    };
    let now = session.clock.elapsed();
    let Some(message) = session.sync.prepare_appearance(ordinal, now) else {
        return;
    };
    if let Some(connection) = link.0.as_mut() {
        super::send(&mut session.sync, &catalog.0, connection, &message, now);
        if session.sync.prepare_appearance(ordinal, now).as_ref() != Some(&message) {
            state.requested = None;
        }
    }
}
