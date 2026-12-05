//! The ridden dinosaur's attributes panel (ADR-0035): genes, quality, rarity, level and the
//! effective stats, all read from the authority's private ledger. K opens and closes it.

mod layout;

pub(in crate::game) use layout::{rarity_color, rarity_name};

use bevy::prelude::*;

use super::{map, stable::StableUiState};

#[derive(Resource, Default)]
pub(in crate::game) struct MountStatusState {
    pub open: bool,
}

pub(in crate::game) struct MountStatusPlugin;

impl Plugin for MountStatusPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MountStatusState>()
            .add_systems(Startup, layout::setup)
            .add_systems(Update, input)
            .add_systems(Update, layout::update.after(input));
    }
}

fn input(
    keys: Res<ButtonInput<KeyCode>>,
    map: Res<map::TacticalMap>,
    stable: Res<StableUiState>,
    mut state: ResMut<MountStatusState>,
) {
    if map.open || stable.open {
        state.open = false;
        return;
    }
    if keys.just_pressed(KeyCode::KeyK) {
        state.open = !state.open;
    }
}
