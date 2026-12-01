//! Sleek, discreet Dino Storm-inspired frontier HUD façade (`ADR-0030`).

mod crest;
mod crest_layout;
mod crest_update;
mod progress;
mod target_plate;
mod theme;

pub(super) use crest::toggle_help;
pub(super) use progress::progress;
pub(super) use theme::display_name;

use bevy::prelude::*;

use super::{GameCatalog, GameFrame, mount_profile::WEAPONS};
use crate::assets::{AssetCatalog, AssetInstance};
use crest::{CrestNodes, spawn_controls_drawer, spawn_crest, update_crest};
use progress::spawn_progress_ribbon;
use target_plate::{TargetNodes, spawn_target_plate, update_target_plate};

#[derive(Resource, Default)]
pub(super) struct ControlsHelpOpen(pub bool);

#[derive(Resource)]
pub(super) struct HudWeaponIcons(pub(super) Vec<Handle<Image>>);

pub(super) fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.init_resource::<ControlsHelpOpen>();
    let weapon_icons: Vec<Handle<Image>> = WEAPONS
        .iter()
        .map(|w| asset_server.load(w.icon_path))
        .collect();
    let initial_icon = weapon_icons[0].clone();
    commands.insert_resource(HudWeaponIcons(weapon_icons));

    spawn_crest(&mut commands, initial_icon);
    spawn_controls_drawer(&mut commands);
    spawn_target_plate(&mut commands);
    spawn_progress_ribbon(&mut commands);
}

/// Update top-left Dino Storm crest, active weapon gauge, and top-center target plate.
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<AssetCatalog>,
    gameplay: Res<GameCatalog>,
    icons: Res<HudWeaponIcons>,
    instances: Query<&AssetInstance>,
    mut crest: CrestNodes,
    mut target_ui: TargetNodes,
) {
    update_crest(&frame, &catalog, &gameplay, &icons, &instances, &mut crest);
    update_target_plate(&frame, &gameplay, &mut target_ui);
}
