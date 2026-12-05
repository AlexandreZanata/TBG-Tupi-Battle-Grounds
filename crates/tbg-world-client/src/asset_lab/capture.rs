//! Reference captures and the observation report used as lab evidence (AF09).
//!
//! The report records what the running client observed, so orientation, socket
//! and metric claims never rest on the exporter's own word (ART-011-I05).

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use serde_json::{Value, json};

use super::LabOptions;
use super::subject::{LabState, animation_states};
use crate::assets::{AnimationBinding, AssetCatalog, AssetInstance, ResolvedSockets};

#[derive(Default)]
pub(super) enum Phase {
    #[default]
    Waiting,
    Saving(PathBuf, f32),
    Done,
}

fn is_reference_node(name: &str) -> bool {
    name == "asset_root" || name.starts_with("probe_") || name.starts_with("socket_")
}

fn round(value: f32) -> f64 {
    (f64::from(value) * 10_000.0).round() / 10_000.0
}

pub(super) fn run(
    mut commands: Commands,
    options: Res<LabOptions>,
    motion: Option<Res<crate::game::lab_motion::LabMotion>>,
    catalog: Res<AssetCatalog>,
    mut state: ResMut<LabState>,
    time: Res<Time>,
    mut phase: Local<Phase>,
    mut exit: MessageWriter<AppExit>,
    children: Query<&Children>,
    named: Query<(&Name, &GlobalTransform)>,
    instances: Query<(
        &AssetInstance,
        Option<&ResolvedSockets>,
        Option<&AnimationBinding>,
    )>,
) {
    if state.capture_requested {
        state.capture_requested = false;
        let name = state.selected_id().map_or("none", |id| id.as_str());
        let path = PathBuf::from(format!("asset-lab-{name}.png"));
        info!("capturing {}", path.display());
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
    let scripted = options.capture.is_some() || options.report.is_some();
    match &*phase {
        Phase::Waiting if scripted && state.settled_seconds >= options.capture_after_seconds => {
            if let Some(path) = &options.report {
                let mut report = observe(&options, &catalog, &state, &children, &named, &instances);
                if let Some(motion) = motion.as_ref() {
                    report["motion"] = motion.report();
                }
                write_report(path, &report);
            }
            *phase = match &options.capture {
                Some(path) => {
                    // The wait below ends when the file exists, so an older capture at the same
                    // path would end it before this one is saved.
                    let _ = std::fs::remove_file(path);
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(path.clone()));
                    Phase::Saving(path.clone(), time.elapsed_secs())
                }
                None => Phase::Done,
            };
        }
        // The screenshot is written asynchronously; leave once it exists or after a bounded wait.
        Phase::Saving(path, started) if path.exists() || time.elapsed_secs() - started > 10.0 => {
            *phase = Phase::Done;
        }
        Phase::Done if scripted => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

fn observe(
    options: &LabOptions,
    catalog: &AssetCatalog,
    state: &LabState,
    children: &Query<&Children>,
    named: &Query<(&Name, &GlobalTransform)>,
    instances: &Query<(
        &AssetInstance,
        Option<&ResolvedSockets>,
        Option<&AnimationBinding>,
    )>,
) -> Value {
    let subject = state.subjects.first().copied();
    let mut nodes = serde_json::Map::new();
    for entity in subject
        .into_iter()
        .flat_map(|root| children.iter_descendants(root))
    {
        if let Ok((name, transform)) = named.get(entity)
            && is_reference_node(name.as_str())
        {
            let at = transform.translation();
            // Breadth-first order reaches the subject's own nodes before an attachment's.
            nodes
                .entry(name.to_string())
                .or_insert_with(|| json!([round(at.x), round(at.y), round(at.z)]));
        }
    }
    let details = subject.and_then(|root| instances.get(root).ok());
    let entry = state.selected_id().and_then(|id| catalog.entry(id));
    let estimate = entry
        .and_then(|e| e.lods.get(state.lod))
        .map(|lod| lod.triangles);
    json!({
        "asset_id": state.selected_id().map(|id| id.as_str()),
        "state": details.map(|(instance, _, _)| format!("{:?}", instance.state)),
        "pose": { "position_cm": [options.position_cm.0, options.position_cm.1], "facing": options.facing },
        "registry": {
            "revision": catalog.registry().map(|registry| registry.revision),
            "lod": state.lod,
            "triangles_estimate": estimate.map(|count| count as usize * state.instances),
        },
        "observed": {
            "fps": state.observed.fps,
            "frame_ms": state.observed.frame_ms,
            "frame_ms_p50": state.frames.percentile(0.50),
            "frame_ms_p95": state.frames.percentile(0.95),
            "frame_ms_p99": state.frames.percentile(0.99),
            "frame_samples": state.frames.len(),
            "entities": state.observed.entities,
            "triangles": state.observed.triangles,
            "vertices": state.observed.vertices,
            "mesh_primitives": state.observed.mesh_primitives,
            "frame_window": state.frames.summary(),
            "materials": state.observed.materials,
            "selection_ready_ms": state.selection_ready_ms,
            "static_wireframe": state.show_wireframe,
            "joints": state.observed.joints,
            "cached_models": catalog.cached_models(),
            "instances": state.subjects.len(),
        },
        "animation": {
            "states": animation_states(catalog, state),
            "current": details.and_then(|(_, _, binding)| binding?.current().map(str::to_owned)),
        },
        "sockets": {
            "resolved": details.and_then(|(_, sockets, _)| sockets).map(|s| s.entities.keys().collect::<Vec<_>>()),
            "missing": details.and_then(|(_, sockets, _)| sockets).map(|s| s.missing.clone()),
        },
        "nodes": nodes,
    })
}

fn write_report(path: &Path, report: &Value) {
    let text = serde_json::to_string_pretty(report).unwrap_or_default();
    if let Err(error) = std::fs::write(path, text + "\n") {
        error!(
            "could not write the lab report to {}: {error}",
            path.display()
        );
    }
}
