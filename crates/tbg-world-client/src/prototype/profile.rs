//! Scripted frame-time capture of the offline scene (PERF01).
//!
//! After the pilot model is ready and a warm-up passes, every real frame
//! time is recorded for a fixed duration, optionally while the camera
//! orbits so all directions of the scene are drawn, then a JSON report is
//! written and the app exits. Vsync is off so the cost, not the display
//! rate, is measured. The report separates the end-to-end frame (which
//! includes presentation), the main-world ECS update (First to Last) and
//! the GPU and CPU time of each render pass from Vulkan timestamp queries.

use std::{fs, path::PathBuf};

use bevy::{diagnostic::DiagnosticsStore, prelude::*, window::PrimaryWindow};
use web_time::Instant;

use crate::{
    assets::{AssetInstance, InstanceState},
    diagnostics::{FrameWindow, PROFILE_WINDOW},
};

use super::{camera::FollowCamera, forest::statics::StaticProps};

const WARMUP_SECONDS: f32 = 5.0;
const ORBIT_DEGREES_PER_SECOND: f32 = 24.0;

#[derive(Clone, Debug)]
pub struct ProfileOptions {
    pub seconds: f32,
    pub report: PathBuf,
    pub orbit: bool,
}

#[derive(Resource)]
pub(super) struct ProfileRun {
    options: ProfileOptions,
    window: FrameWindow,
    update: FrameWindow,
    update_started: Option<Instant>,
    ready_at: Option<f32>,
    written: bool,
}

impl ProfileRun {
    pub(super) fn new(options: ProfileOptions) -> Self {
        Self {
            options,
            window: FrameWindow::with_capacity(PROFILE_WINDOW),
            update: FrameWindow::with_capacity(PROFILE_WINDOW),
            update_started: None,
            ready_at: None,
            written: false,
        }
    }
}

/// First system of the frame: start timing the main-world update.
pub(super) fn begin_update(mut run: ResMut<ProfileRun>) {
    run.update_started = Some(Instant::now());
}

/// Mean milliseconds of each render-pass diagnostic, keyed by its path.
fn render_passes(store: &DiagnosticsStore) -> serde_json::Map<String, serde_json::Value> {
    store
        .iter()
        .filter(|diagnostic| diagnostic.path().as_str().starts_with("render/"))
        .filter_map(|diagnostic| {
            let mean = diagnostic.average()?;
            Some((
                diagnostic.path().as_str().to_owned(),
                serde_json::json!((mean * 1000.0).round() / 1000.0),
            ))
        })
        .collect()
}

pub(super) fn record(
    time: Res<Time<Real>>,
    store: Res<DiagnosticsStore>,
    mut run: ResMut<ProfileRun>,
    mut camera: ResMut<FollowCamera>,
    statics: Option<Res<StaticProps>>,
    instances: Query<&AssetInstance>,
    entities: Query<Entity>,
    meshes: Query<(), With<Mesh3d>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let Some(ready_at) = run.ready_at else {
        let ready = !instances.is_empty()
            && instances
                .iter()
                .all(|instance| matches!(instance.state, InstanceState::Ready))
            && statics.is_none_or(|statics| statics.settled());
        if ready {
            run.ready_at = Some(now);
        }
        return;
    };
    let elapsed = now - ready_at;
    if elapsed < WARMUP_SECONDS || run.written {
        return;
    }
    if run.options.orbit {
        camera.orbit(ORBIT_DEGREES_PER_SECOND * time.delta_secs());
    }
    run.window.push(time.delta_secs() * 1000.0);
    if let Some(started) = run.update_started {
        let update = started.elapsed().as_secs_f32() * 1000.0;
        run.update.push(update);
    }
    if elapsed < WARMUP_SECONDS + run.options.seconds {
        return;
    }
    let report = serde_json::json!({
        "scene": "raptor-prototype",
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "vsync": false,
        "orbit": run.options.orbit,
        "viewport": [window.physical_width(), window.physical_height()],
        "ready_after_seconds": (ready_at * 100.0).round() / 100.0,
        "entities": entities.iter().count(),
        "mesh_entities": meshes.iter().count(),
        "frames": run.window.summary(),
        "main_world_update": run.update.summary(),
        "render_passes": render_passes(&store),
        "frame_ms_samples": run.window.samples(),
        "update_ms_samples": run.update.samples(),
    });
    let text = serde_json::to_string_pretty(&report).unwrap_or_default();
    if fs::write(&run.options.report, text + "\n").is_err() {
        error!("The profile report could not be written");
    }
    run.written = true;
    exit.write(AppExit::Success);
}
