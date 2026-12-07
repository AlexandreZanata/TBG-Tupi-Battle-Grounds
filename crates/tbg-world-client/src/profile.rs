//! Scripted frame-time capture shared by the offline scene and the online client (PERF01).
//!
//! Once the mode marks its scene ready ([`ProfileReady`]) and a warm-up
//! passes, every real frame time is recorded for a fixed duration, then a
//! JSON report is written and the app exits. Vsync is off so the cost, not the display
//! rate, is measured. The report separates the end-to-end frame (which
//! includes presentation), the main-world ECS update (First to Last) and
//! the GPU and CPU time of each render pass from Vulkan timestamp queries.

mod lights;
mod render_assets;

use std::{fs, path::PathBuf};

use bevy::{diagnostic::DiagnosticsStore, prelude::*, window::PrimaryWindow};
use web_time::Instant;

use crate::diagnostics::{FrameWindow, PROFILE_WINDOW};

/// The owner's 120 FPS goal (PERF00): any longer frame is worth a trace.
const SLOW_FRAME_MS: f32 = 1000.0 / 120.0;
/// Software presentation (Xvfb) makes every frame slow; the samples keep them all.
const SLOW_FRAME_LOGS: u32 = 64;
const WARMUP_SECONDS: f32 = 5.0;

#[derive(Clone, Debug)]
pub struct ProfileOptions {
    pub seconds: f32,
    pub report: PathBuf,
    pub orbit: bool,
}

/// Set by the running mode once its scene is fully presented.
#[derive(Resource, Default)]
pub struct ProfileReady(pub bool);

#[derive(Resource)]
pub struct ProfileRun {
    scene: &'static str,
    options: ProfileOptions,
    window: FrameWindow,
    update: FrameWindow,
    update_started: Option<Instant>,
    ready_at: Option<f32>,
    slow_logged: u32,
    written: bool,
}

impl ProfileRun {
    /// Seconds into the recording, once it has started.
    pub fn recording(&self, now: f32) -> Option<f32> {
        self.ready_at
            .map(|ready| now - ready - WARMUP_SECONDS)
            .filter(|elapsed| *elapsed >= 0.0 && !self.written)
    }

    /// Seconds elapsed since the scene became ready, before the report is written.
    pub fn since_ready(&self, now: f32) -> Option<f32> {
        self.ready_at
            .map(|ready| (now - ready).max(0.0))
            .filter(|_| !self.written)
    }

    pub fn orbit(&self) -> bool {
        self.options.orbit
    }
}

/// Add the profiler to an app whose DefaultPlugins are already installed.
pub fn install(app: &mut App, scene: &'static str, options: ProfileOptions) {
    render_assets::install(app);
    app.insert_resource(ProfileRun {
        scene,
        options,
        window: FrameWindow::with_capacity(PROFILE_WINDOW),
        update: FrameWindow::with_capacity(PROFILE_WINDOW),
        update_started: None,
        ready_at: None,
        slow_logged: 0,
        written: false,
    })
    .init_resource::<ProfileReady>()
    .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
    .add_systems(First, begin_update)
    .add_systems(Last, record);
}

/// First system of the frame: start timing the main-world update.
fn begin_update(mut run: ResMut<ProfileRun>) {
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

fn record(
    time: Res<Time<Real>>,
    store: Res<DiagnosticsStore>,
    ready: Res<ProfileReady>,
    asset_probe: Res<render_assets::AssetProbe>,
    lights: lights::LightBudget,
    mut run: ResMut<ProfileRun>,
    entities: Query<Entity>,
    meshes: Query<(), With<Mesh3d>>,
    window: Single<&Window, With<PrimaryWindow>>,
    settings: Option<Res<crate::game::settings::SettingsState>>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let Some(ready_at) = run.ready_at else {
        if ready.0 {
            run.ready_at = Some(now);
        }
        return;
    };
    let elapsed = now - ready_at;
    if elapsed < WARMUP_SECONDS || run.written {
        return;
    }
    if !asset_probe.requested() {
        let frame = time.delta_secs() * 1000.0;
        run.window.push(frame);
        let update = run
            .update_started
            .map(|started| started.elapsed().as_secs_f32() * 1000.0);
        if let Some(update) = update {
            run.update.push(update);
        }
        // Slow frames are logged with the scene size so a hitch can be traced to
        // what entered or left the view.
        if frame > SLOW_FRAME_MS && run.slow_logged < SLOW_FRAME_LOGS {
            run.slow_logged += 1;
            warn!(
                "Profile slow frame {frame:.2} ms (update {:.2} ms) at {elapsed:.2} s, {} entities",
                update.unwrap_or_default(),
                entities.iter().count()
            );
        }
    }
    if elapsed < WARMUP_SECONDS + run.options.seconds {
        return;
    }
    let Some(assets) = asset_probe.result() else {
        return;
    };
    let report = serde_json::json!({
        "scene": run.scene,
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "vsync": !matches!(window.present_mode, bevy::window::PresentMode::AutoNoVsync),
        "orbit": run.options.orbit,
        "viewport": [window.physical_width(), window.physical_height()],
        "ready_after_seconds": (ready_at * 100.0).round() / 100.0,
        "entities": entities.iter().count(),
        "mesh_entities": meshes.iter().count(),
        "gpu_image_assets": assets.images,
        "mesh_materials": { "unique_ids": assets.material_ids, "extracted_instances": assets.material_instances },
        "shadow_lights": lights.snapshot(),
        // The profile in effect, and whether the hardware chose it.
        "graphics": settings.map(|settings| serde_json::json!({
            "detail": settings.detail,
            "automatic": settings.follows_hardware(),
            "recommended": settings.recommended_detail,
            "budget": settings.detail.budget(),
        })),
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
