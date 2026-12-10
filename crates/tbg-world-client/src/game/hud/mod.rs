//! Ancestral Frontier HUD for vital signs, local equipment and target feedback.

mod crest;
mod crest_layout;
mod crest_update;
pub(super) mod identity;
pub(in crate::game) mod look_portrait;
pub(in crate::game) mod lunar;
mod progress;
pub(in crate::game) mod selector;
pub(super) mod stamina;
mod target_plate;
pub(in crate::game) mod theme;
pub(in crate::game) mod viewport;

pub(in crate::game) use crest::VitalsSlot;
pub(super) use crest::toggle_help;
pub(in crate::game) use crest_layout::gauge;
pub(super) use crest_update::sync_perspective;
pub(super) use progress::progress;
pub(super) use theme::display_name;

use bevy::prelude::*;

use super::{GameCatalog, GameFrame, orders::Orders, settings::SettingsState};
use crate::assets::{AssetCatalog, AssetInstance};
use crest::{CrestNodes, spawn_controls_drawer, spawn_crest, update_crest};
use target_plate::{TargetNodes, spawn_target_plate, update_target_plate};

#[derive(Resource, Default)]
pub(super) struct ControlsHelpOpen(pub bool);

pub(super) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<SettingsState>,
) {
    commands.init_resource::<ControlsHelpOpen>();
    commands.init_resource::<selector::KeyboardFocus>();

    let locale = settings.active_locale();
    let crest = spawn_crest(&mut commands, locale, &asset_server);
    spawn_controls_drawer(&mut commands, locale, crest);
    spawn_target_plate(&mut commands, &asset_server);
}

/// Update the top-left unit frames and top-center target plate.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<AssetCatalog>,
    gameplay: Res<GameCatalog>,
    orders: Res<Orders>,
    settings: Res<SettingsState>,
    instances: Query<&AssetInstance>,
    time: Res<Time>,
    mut crest: CrestNodes,
    mut target_ui: TargetNodes,
    mut viewport: viewport::HudViewport,
) {
    viewport.resize();
    if frame.status == super::ClientStatus::AwaitingBaseline
        && frame.arrival.is_some_and(|arrival| {
            super::road_crossing::presentation_offset(
                &gameplay.0,
                Some(arrival),
                arrival.from,
                frame.region_id,
            )
            .is_some()
        })
    {
        return;
    }
    let locale = settings.active_locale();
    update_crest(
        &frame,
        &catalog,
        &gameplay,
        &instances,
        locale,
        time.delta_secs(),
        &mut crest,
    );
    update_target_plate(&frame, &gameplay, &orders, locale, &mut target_ui);
}
