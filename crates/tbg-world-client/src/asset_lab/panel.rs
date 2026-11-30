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
        TextFont::from_font_size(14.0),
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            left: px(8),
            width: px(330),
            max_width: percent(35),
            max_height: percent(96),
            overflow: Overflow::clip(),
            padding: UiRect::all(px(12)),
            ..default()
        },
        // Keeps the panel legible over any model or background.
        BackgroundColor(Color::srgba(0.037, 0.052, 0.075, 0.95)),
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
            "TBG Origins Asset Lab\nRegistry {} | {} models\n",
            registry.revision,
            registry.len()
        ),
        (CatalogState::Loading, _) => writeln!(text, "TBG Origins Asset Lab | loading registry"),
        _ => writeln!(text, "TBG Origins Asset Lab | REGISTRY REJECTED OR MISSING"),
    };
    let visible = 9;
    let first = state
        .selected
        .saturating_sub(visible / 2)
        .min(state.ids.len().saturating_sub(visible));
    for (index, id) in state.ids.iter().enumerate().skip(first).take(visible) {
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
        let _ = writeln!(text, "{:?}", instance.state);
        if let Some(sockets) = sockets
            && !(sockets.entities.is_empty() && sockets.missing.is_empty())
        {
            let resolved: Vec<&str> = sockets.entities.keys().map(String::as_str).collect();
            let _ = writeln!(text, "sockets: {resolved:?} missing {:?}", sockets.missing);
        }
    }
    let observed = state.observed;
    let _ = writeln!(
        text,
        "\nFrame {:.0} fps | {:.2} ms\n{} entities | {} triangles\n{} materials | {} joints | {} cached",
        observed.fps,
        observed.frame_ms,
        observed.entities,
        observed.triangles,
        observed.materials,
        observed.joints,
        catalog.cached_models()
    );
    if let Some(ms) = state.selection_ready_ms {
        let _ = writeln!(text, "Ready in {ms:.0} ms (cache may apply)");
    }
    if state.show_wireframe {
        let _ = writeln!(text, "Wireframe | first static subject");
    }
    let _ = write!(
        text,
        "\nUp/Down model | Drag/Wheel camera\n\
         Left/Right clip | Space pause\n\
         R restart | +/- clip speed\n\
         K bones | O sockets | E attach probe\n\
         V wireframe | L LOD | I instances\n\
         F12 capture"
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
        "\n{} | Rig {}\nStand-in {} | Review {}\n{}",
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
            "{} LOD {index} | {} tris estimated\n  {} bytes",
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
