//! Text panel: the registry list, the selected entry and observed statistics.

use std::fmt::Write;

use bevy::prelude::*;

use super::subject::{LabState, animation_states};
use crate::assets::{AssetCatalog, AssetInstance, CatalogState, ResolvedSockets};

#[derive(Component)]
pub(super) struct PanelText;

pub(super) fn setup(mut commands: Commands, options: Res<super::LabOptions>) {
    if options.hide_panel {
        return;
    }
    commands.spawn((
        PanelText,
        Text::new("TBG Origins Asset Lab"),
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            left: px(8),
            padding: UiRect::all(px(8)),
            ..default()
        },
        // Keeps the panel legible over any model or background.
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
    ));
}

pub(super) fn refresh(
    catalog: Res<AssetCatalog>,
    state: Res<LabState>,
    instances: Query<(&AssetInstance, Option<&ResolvedSockets>)>,
    mut panels: Query<&mut Text, With<PanelText>>,
) {
    let mut text = String::new();
    let _ = match (catalog.state(), catalog.registry()) {
        (CatalogState::Ready, Some(registry)) => writeln!(
            text,
            "TBG Origins Asset Lab | registry revision {} | {} asset(s)",
            registry.revision,
            registry.len()
        ),
        (CatalogState::Loading, _) => writeln!(text, "TBG Origins Asset Lab | loading registry"),
        _ => writeln!(text, "TBG Origins Asset Lab | REGISTRY REJECTED OR MISSING"),
    };
    for (index, id) in state.ids.iter().enumerate() {
        let _ = writeln!(
            text,
            "{} {id}",
            if index == state.selected { ">" } else { " " }
        );
    }
    if let Some(id) = state.selected_id() {
        describe_selection(&mut text, &catalog, &state, id);
    }
    if let Some((instance, sockets)) = state.subjects.first().and_then(|e| instances.get(*e).ok()) {
        let _ = writeln!(text, "state: {:?}", instance.state);
        if let Some(sockets) = sockets {
            let resolved: Vec<&str> = sockets.entities.keys().map(String::as_str).collect();
            let _ = writeln!(text, "sockets: {resolved:?} missing {:?}", sockets.missing);
        }
    }
    let observed = state.observed;
    let _ = writeln!(
        text,
        "observed: {:.0} fps | {:.2} ms | {} entities | {} triangles | {} joints | {} cached model(s)",
        observed.fps,
        observed.frame_ms,
        observed.entities,
        observed.triangles,
        observed.joints,
        catalog.cached_models()
    );
    let _ = write!(
        text,
        "Up/Down asset  Left/Right animation  Space pause  R restart  +/- speed\n\
         K skeleton  O sockets  L LOD  I instances  E attach probe  F12 capture  drag/wheel camera"
    );
    for mut panel in &mut panels {
        if panel.0 != text {
            panel.0.clone_from(&text);
        }
    }
}

fn describe_selection(
    text: &mut String,
    catalog: &AssetCatalog,
    state: &LabState,
    id: &crate::assets::AssetId,
) {
    let Some(entry) = catalog.entry(id) else {
        let _ = writeln!(text, "{id}: not in the registry (placeholder shown)");
        return;
    };
    let _ = writeln!(
        text,
        "type {} | rig {} | placeholder {} | visual review {} | {}",
        entry.asset_type.label(),
        entry.rig.as_deref().unwrap_or("none"),
        entry.placeholder,
        if entry.visual_approved {
            "approved"
        } else {
            "pending"
        },
        entry.license
    );
    for (index, lod) in entry.lods.iter().enumerate() {
        let _ = writeln!(
            text,
            "{} lod{index}: {} triangles (registry estimate), {} bytes",
            if index == state.lod { ">" } else { " " },
            lod.triangles,
            lod.bytes
        );
    }
    let states = animation_states(catalog, state);
    if !states.is_empty() {
        let _ = writeln!(
            text,
            "animation: {} of {states:?} | speed {:.2}x{} | {} instance(s)",
            states.get(state.animation).map_or("-", String::as_str),
            state.speed,
            if state.paused { " paused" } else { "" },
            state.instances
        );
    }
}
