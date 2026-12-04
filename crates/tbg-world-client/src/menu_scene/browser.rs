//! Run the presentation in the browser launcher's disposable canvas.

use super::MenuScenePlugin;
use crate::game::settings::{SettingsState, storage};
use bevy::{asset::AssetMetaCheck, prelude::*};
use std::cell::RefCell;

thread_local! {
    static SELECTION: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn select(id: &str) {
    if matches!(id, "human_base" | "frontier_soldier" | "relic_scout") {
        SELECTION.with(|pending| pending.replace(Some(id.to_owned())));
    }
}

fn apply_selection(mut settings: ResMut<SettingsState>) {
    if let Some(id) = SELECTION.with(|pending| pending.take()) {
        settings.appearance = id;
    }
}

pub fn run(appearance: &str) {
    select(appearance);
    App::new()
        .insert_resource(storage::load())
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: "assets".into(),
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        canvas: Some("#tbg-origins".into()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(MenuScenePlugin)
        .add_systems(PreUpdate, apply_selection)
        .run();
}
