//! Optional prototype diagnostics, practice feedback and persistent attribution.

use std::fmt::Write;

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};

use crate::{
    ATTRIBUTION,
    assets::{AssetCatalog, AssetInstance, InstanceState},
};

use super::{
    TITLE,
    animation::Playback,
    camera::FollowCamera,
    controls::{Pilot, Training, is_impact},
    forest::Forest,
};

#[derive(Component)]
pub(super) struct Panel;

#[derive(Component)]
pub(super) struct Readout;

#[derive(Component)]
pub(super) struct Status;

#[derive(Resource)]
pub(super) struct Overlay {
    visible: bool,
    next_sample: f32,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            visible: true,
            next_sample: 0.0,
        }
    }
}

fn at(left: Val, right: Val, top: Val, bottom: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left,
        right,
        top,
        bottom,
        padding: UiRect::axes(px(14), px(10)),
        max_width: percent(72),
        ..default()
    }
}

fn panel(commands: &mut Commands, node: Node, text: &str, font: f32) -> Entity {
    commands
        .spawn((
            Panel,
            RelativeCursorPosition::default(),
            node,
            Text::new(text),
            TextFont::from_font_size(font),
            TextColor(Color::srgb(0.96, 0.96, 0.86)),
            BackgroundColor(Color::srgba(0.04, 0.08, 0.065, 0.91)),
        ))
        .id()
}

pub(super) fn setup(mut commands: Commands) {
    panel(
        &mut commands,
        at(px(18), auto(), px(16), auto()),
        &format!("{TITLE}\nAncestral Forest - Test Grounds\nOffline practice"),
        17.0,
    );
    let readout = panel(
        &mut commands,
        at(auto(), px(18), px(16), auto()),
        "Loading the pilot",
        15.0,
    );
    commands.entity(readout).insert(Readout);
    let status = panel(
        &mut commands,
        at(px(18), auto(), auto(), px(103)),
        "Select the training totem",
        15.0,
    );
    commands.entity(status).insert(Status);
    let credit = panel(
        &mut commands,
        at(px(18), auto(), auto(), px(16)),
        ATTRIBUTION,
        12.0,
    );
    // The attribution is visible when diagnostics are hidden.
    commands.entity(credit).remove::<Panel>();
}

pub(super) fn update(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    diagnostics: Res<DiagnosticsStore>,
    catalog: Res<AssetCatalog>,
    training: Res<Training>,
    camera: Res<FollowCamera>,
    forest: Res<Forest>,
    pilot: Single<(&Pilot, &Playback, &Transform, &AssetInstance)>,
    entities: Query<Entity>,
    mut overlay: ResMut<Overlay>,
    mut panels: Query<&mut Visibility, With<Panel>>,
    mut readout: Single<&mut Text, (With<Readout>, Without<Status>)>,
    mut status: Single<&mut Text, (With<Status>, Without<Readout>)>,
) {
    if window.focused && keys.just_pressed(KeyCode::F4) {
        overlay.visible = !overlay.visible;
        for mut panel in &mut panels {
            *panel = if overlay.visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
    if !overlay.visible || time.elapsed_secs() < overlay.next_sample {
        return;
    }
    overlay.next_sample = time.elapsed_secs() + 0.12;

    let (pilot, playback, transform, asset) = *pilot;
    let clip = catalog
        .entry(&asset.id)
        .and_then(|entry| entry.animations.get(playback.state()))
        .map_or("Waiting", String::as_str);

    readout.0.clear();
    let _ = write!(
        readout.0,
        "DIAGNOSTICS\n{:.0} FPS | {:.1} ms\nModel {}\nState {} | Clip {clip}\nSpeed {:.2} m/s\nCamera {} | {:.1} m\nOrbit {:.0} deg | Pitch {:.0} deg\nCooldown {:.2} s\nEntities {} | LOD {}",
        diagnostic(&diagnostics, FrameTimeDiagnosticsPlugin::FPS),
        diagnostic(&diagnostics, FrameTimeDiagnosticsPlugin::FRAME_TIME),
        asset.id,
        playback.state(),
        pilot.speed,
        camera.label(),
        camera.distance,
        camera.yaw_degrees(),
        camera.pitch_degrees(),
        training.cooldown(),
        entities.iter().count(),
        asset.lod,
    );
    if matches!(asset.state, InstanceState::Fallback(_)) {
        readout.0.push_str("\nPilot asset unavailable");
    }

    let target = forest.target();
    let player = Vec2::new(transform.translation.x, transform.translation.z);
    let selection = if training.selected {
        "Training totem"
    } else {
        "No target"
    };
    let cue = if is_impact(playback) {
        "Bite contact"
    } else {
        training.status()
    };
    status.0.clear();
    let _ = write!(
        status.0,
        "{selection} | {:.1} m / {:.1} m reach | Hits {}\n{cue}\nWASD move | Click or Tab selects | Space bites\nQ/E or right drag orbit | Scroll zoom | F1-F3 view | F4 HUD | F5 model",
        player.distance(target),
        training.range(),
        training.hits,
    );
}

fn diagnostic(diagnostics: &DiagnosticsStore, path: bevy::diagnostic::DiagnosticPath) -> f64 {
    diagnostics
        .get(&path)
        .and_then(|item| item.smoothed())
        .unwrap_or(0.0)
}
