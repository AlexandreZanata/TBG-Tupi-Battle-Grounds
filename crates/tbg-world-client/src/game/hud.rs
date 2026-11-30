//! Shared connection, view status and persistent gameplay attribution.

use std::fmt::Write;

use bevy::prelude::*;
use tbg_world_core::preview_region_key;

use crate::assets::{AssetCatalog, AssetInstance, CatalogState, InstanceState};

use super::{ClientStatus, GameFrame};

const ATTRIBUTION: &str = "Tupi Battle Grounds (TBG) | Alexandre Zanata (@AlexandreZanata)\n\
Creator: https://github.com/AlexandreZanata\n\
Original repository: https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds";

#[derive(Component)]
pub(super) struct StatusText;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        StatusText,
        Text::new("Connecting"),
        TextFont::from_font_size(18.0),
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(16),
            padding: UiRect::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.08, 0.09, 0.90)),
    ));
    // Full reference URLs remain readable on the persistent native/web HUD.
    commands.spawn((
        Text::new(ATTRIBUTION),
        TextFont::from_font_size(13.0),
        TextColor(Color::srgb(0.93, 0.95, 0.91)),
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            bottom: px(16),
            max_width: percent(90),
            padding: UiRect::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.08, 0.09, 0.90)),
    ));
}

pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<AssetCatalog>,
    instances: Query<&AssetInstance>,
    panel: Single<&mut Text, With<StatusText>>,
) {
    let mut text = String::from(frame.status.label());
    match frame.region_id.and_then(preview_region_key) {
        Some("capital") => text.push_str("  |  Capital"),
        Some("outer-forest") => text.push_str("  |  Outer Forest"),
        _ => {}
    }
    if let Some(tick) = frame.server_tick {
        let nearby = frame.entities.iter().filter(|entity| !entity.local).count();
        let _ = write!(text, "\n{nearby} nearby  |  Server tick {tick}");
    }
    match frame.status {
        ClientStatus::Active => text.push_str("\nMove with WASD or the arrow keys"),
        ClientStatus::Closed(_) => text.push_str("\nPress R to reconnect"),
        _ => {}
    }
    match catalog.state() {
        CatalogState::Loading => text.push_str("\nLoading presentation assets"),
        CatalogState::Failed => text.push_str("\nPresentation registry unavailable"),
        CatalogState::Ready
            if instances
                .iter()
                .any(|instance| matches!(instance.state, InstanceState::Fallback(_))) =>
        {
            text.push_str("\nAn asset is using the fallback model");
        }
        CatalogState::Ready => {}
    }
    let mut panel = panel.into_inner();
    if panel.0 != text {
        panel.0 = text;
    }
}
