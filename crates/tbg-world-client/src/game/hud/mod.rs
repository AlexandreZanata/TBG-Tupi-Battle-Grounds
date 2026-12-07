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
pub(super) use progress::progress;
pub(super) use theme::display_name;

use bevy::prelude::*;

use super::{
    GameCatalog, GameFrame, mount_profile::WEAPONS, orders::Orders, settings::SettingsState,
};
use crate::assets::{AssetCatalog, AssetInstance};
use crest::{CrestNodes, spawn_controls_drawer, spawn_crest, update_crest};
use target_plate::{TargetNodes, spawn_target_plate, update_target_plate};

#[derive(Resource, Default)]
pub(super) struct ControlsHelpOpen(pub bool);

#[derive(Resource)]
pub(super) struct HudWeaponIcons(pub(super) Vec<Handle<Image>>);

pub(super) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<SettingsState>,
) {
    commands.init_resource::<ControlsHelpOpen>();
    commands.init_resource::<selector::KeyboardFocus>();
    let weapon_icons: Vec<Handle<Image>> = WEAPONS
        .iter()
        .map(|w| asset_server.load(w.icon_path))
        .collect();
    let initial_icon = weapon_icons[0].clone();
    commands.insert_resource(HudWeaponIcons(weapon_icons));

    let locale = settings.active_locale();
    let crest = spawn_crest(&mut commands, initial_icon, locale, &asset_server);
    spawn_controls_drawer(&mut commands, locale, crest);
    spawn_target_plate(&mut commands, &asset_server);
}

/// Update the top-left unit frames, active weapon gauge, and top-center target plate.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<AssetCatalog>,
    gameplay: Res<GameCatalog>,
    icons: Res<HudWeaponIcons>,
    orders: Res<Orders>,
    settings: Res<SettingsState>,
    instances: Query<&AssetInstance>,
    time: Res<Time>,
    mut crest: CrestNodes,
    mut target_ui: TargetNodes,
    mut viewport: viewport::HudViewport,
) {
    viewport.resize();
    let locale = settings.active_locale();
    update_crest(
        &frame,
        &catalog,
        &gameplay,
        &icons,
        &instances,
        locale,
        time.delta_secs(),
        &mut crest,
    );
    update_target_plate(&frame, &gameplay, &orders, locale, &mut target_ui);
}
