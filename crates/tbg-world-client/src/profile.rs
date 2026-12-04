//! Scripted frame-time capture shared by the offline scene and the online client (PERF01).
//!
//! Once the mode marks its scene ready ([`ProfileReady`]) and a warm-up
//! passes, every real frame time is recorded for a fixed duration, then a
//! JSON report is written and the app exits. The report keeps the end-to-end
//! frame time, main-world update and observed render pass timings separate.

mod lights;
mod observations;
mod render_assets;
mod session;
mod ui_churn;

pub use session::SessionSample;

use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::renderer::RenderAdapterInfo,
    time::TimeSystems,
    window::{PresentMode, PrimaryWindow},
};
use serde::Serialize;
use web_time::Instant;

use crate::{diagnostics::FrameWindow, game::settings::SettingsState};

/// The owner's 120 FPS goal (PERF00): any longer frame is worth a trace.
const SLOW_FRAME_MS: f32 = 1000.0 / 120.0;
const SLOW_FRAME_DETAILS: usize = 64;
const CAPTURE_SAMPLES_PER_SECOND: usize = 480;
const MAX_CAPTURE_SAMPLES: usize = 1_000_000;
pub const PROFILE_DEFAULT_WARMUP_SECONDS: f32 = 5.0;

#[derive(Clone, Debug)]
pub struct ProfileOptions {
    pub seconds: f32,
    pub warmup_seconds: f32,
    pub report: PathBuf,
    pub orbit: bool,
    /// Keep the saved VSync, frame limit and background cap instead of measuring capacity.
    pub respect_display: bool,
    /// Per-pass CPU/GPU spans. They add timestamp and pipeline statistics queries to every
    /// pass, which players do not run; turn them off to measure the game's own submission cost.
    pub render_diagnostics: bool,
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
    render: observations::RenderObservations,
    update_started: Option<Instant>,
    ready_at: Option<f32>,
    recorded_seconds: Option<f32>,
    slow_frames: Vec<SlowFrame>,
    session: Option<session::SessionObservation>,
    ui_churn: ui_churn::UiChurn,
    written: bool,
}

#[derive(Serialize)]
struct SlowFrame {
    elapsed_seconds: f32,
    frame_ms: f32,
    main_update_ms: f32,
    entities: usize,
}

impl ProfileRun {
    /// Seconds into the recording, once it has started.
    pub fn recording(&self, now: f32) -> Option<f32> {
        self.ready_at
            .map(|ready| now - ready - self.options.warmup_seconds)
            .filter(|elapsed| *elapsed >= 0.0 && self.recorded_seconds.is_none())
    }

    pub fn orbit(&self) -> bool {
        self.options.orbit
    }

    /// Record what the online session did this frame; only the recording window counts.
    pub fn observe_session(&mut self, now: f32, sample: &SessionSample) {
        if let Some(elapsed) = self.recording(now) {
            self.session
                .get_or_insert_with(Default::default)
                .record(elapsed, sample);
        }
    }

    fn sample(
        &mut self,
        frame_seconds: f32,
        elapsed: f32,
        store: &DiagnosticsStore,
        entities: &Query<Entity>,
    ) {
        if frame_seconds <= elapsed
            && let Some(started) = self.update_started
        {
            let frame_ms = frame_seconds * 1000.0;
            let main_update_ms = started.elapsed().as_secs_f32() * 1000.0;
            self.window.push(frame_ms);
            self.update.push(main_update_ms);
            self.render.record(store, started);
            if frame_ms > SLOW_FRAME_MS && self.slow_frames.len() < SLOW_FRAME_DETAILS {
                self.slow_frames.push(SlowFrame {
                    elapsed_seconds: elapsed,
                    frame_ms,
                    main_update_ms,
                    entities: entities.iter().len(),
                });
            }
        }
        if elapsed >= self.options.seconds {
            self.recorded_seconds = Some(elapsed);
        }
    }
}

/// Add the profiler to an app whose DefaultPlugins are already installed.
pub fn install(app: &mut App, scene: &'static str, options: ProfileOptions) {
    let capacity = (options.seconds.ceil() as usize)
        .saturating_mul(CAPTURE_SAMPLES_PER_SECOND)
        .min(MAX_CAPTURE_SAMPLES);
    if options.render_diagnostics {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    }
    render_assets::install(app);
    app.insert_resource(ProfileRun {
        scene,
        options,
        window: FrameWindow::with_capacity(capacity),
        update: FrameWindow::with_capacity(capacity),
        render: observations::RenderObservations::default(),
        update_started: None,
        ready_at: None,
        recorded_seconds: None,
        slow_frames: Vec::with_capacity(SLOW_FRAME_DETAILS),
        session: None,
        ui_churn: ui_churn::UiChurn::default(),
        written: false,
    })
    .init_resource::<ProfileReady>()
    .add_systems(First, begin_update.after(TimeSystems))
    .add_systems(Last, (ui_churn::observe, record).chain());
}

/// Start timing after the clock update so explicit frame pacing is outside this scope.
fn begin_update(mut run: ResMut<ProfileRun>) {
    run.update_started = Some(Instant::now());
}

fn record(
    time: Res<Time<Real>>,
    store: Res<DiagnosticsStore>,
    ready: Res<ProfileReady>,
    asset_probe: Res<render_assets::AssetProbe>,
    adapter: Option<Res<RenderAdapterInfo>>,
    settings: Option<Res<SettingsState>>,
    hardware: Option<Res<crate::game::settings::hardware::HardwareGraphics>>,
    lights: lights::LightBudget,
    mut run: ResMut<ProfileRun>,
    entities: Query<Entity>,
    meshes: Query<Option<&ViewVisibility>, With<Mesh3d>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let Some(ready_at) = run.ready_at else {
        if ready.0 {
            run.ready_at = Some(now);
        }
        return;
    };
    if run.written {
        return;
    }
    if let Some(elapsed) = run.recording(now) {
        run.sample(time.delta_secs(), elapsed, &store, &entities);
    }
    let Some(recorded_seconds) = run.recorded_seconds else {
        return;
    };
    let Some(assets) = asset_probe.result() else {
        return;
    };
    let mut report = serde_json::json!({
        "report_version": 3,
        "scene": run.scene,
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "finished_unix_seconds": observations::finished_unix_seconds(),
        "host_os": std::env::consts::OS,
        "renderer": observations::renderer(adapter.as_deref()),
        "graphics": settings.as_deref().map(|settings| serde_json::json!({
            "preset": settings.detail.label(),
            "configuration": settings.detail.configuration(),
            "effective": hardware.as_deref().map(|hardware| hardware.effective(settings.detail)),
        })),
        "hardware": hardware.as_deref(),
        "vsync": matches!(window.present_mode, PresentMode::AutoVsync | PresentMode::Fifo | PresentMode::FifoRelaxed | PresentMode::Mailbox),
        "present_mode_requested": format!("{:?}", window.present_mode),
        "orbit": run.options.orbit,
        "capture_mode": if run.options.respect_display { "presented" } else { "capacity" },
        "display": settings.as_deref().map(|settings| serde_json::json!({
            "preferences": settings.display,
            "frame_limit_fps": settings.display.frame_limit.fps(),
        })),
        "session": run.session.as_ref().map(session::SessionObservation::summary),
        "viewport": [window.physical_width(), window.physical_height()],
        "ready_after_seconds": (ready_at * 100.0).round() / 100.0,
        "capture": {
            "warmup_seconds": run.options.warmup_seconds,
            "requested_seconds": run.options.seconds,
            "recorded_seconds": recorded_seconds,
            "frame_samples_discarded": run.window.discarded(),
            "update_samples_discarded": run.update.discarded(),
        },
        "entities": entities.iter().count(),
        "mesh_entities": meshes.iter().count(),
        "view_visible_mesh_entities": meshes.iter().flatten().filter(|visibility| visibility.get()).count(),
        "process_memory": observations::process_memory(),
        "gpu_image_assets": assets.images,
        "mesh_materials": { "unique_ids": assets.material_ids, "extracted_instances": assets.material_instances },
        "shadow_lights": lights.snapshot(),
        "frames": run.window.summary(),
        "main_world_update": run.update.summary(),
        "render_passes": run.render.means(),
        "render_pass_observations": run.render.counts(),
        "frame_ms_samples": run.window.samples(),
        "update_ms_samples": run.update.samples(),
        "slow_frame_samples": run.slow_frames,
        "measurement_scope": {
            "present_mode": "VSync and present mode describe the window request; the backend can fall back.",
            "capture_mode": "capacity ignores saved VSync and frame limits; presented keeps them (--profile-respect-display).",
            "session": "Observed by the online client while recording: connection, region content keys and server-confirmed route. Absent for offline scenes.",
            "visible_meshes": "Mesh entities marked view-visible by Bevy at report time.",
            "main_world": "Main schedule elapsed after the First clock update through the Last sampler.",
            "render_passes": "Latest finite value per diagnostic path per publication during capture. CPU/GPU paths ending in elapsed_cpu or elapsed_gpu are milliseconds; passes can overlap.",
            "gpu_total": "Unavailable. Summing render diagnostic spans can double-count GPU work.",
            "driver_vram": "Unavailable. GPU image descriptor bytes exclude buffers, driver allocations and residency.",
            "external_telemetry": "GPU load, clocks, temperature, power, draw submissions, per-thread CPU and OS presentation timings require external instrumentation.",
        },
    });
    // Added outside the macro above, which is at the default recursion limit.
    report["ui_changes"] = serde_json::json!(run.ui_churn.summary());
    report["render_diagnostics"] = run.options.render_diagnostics.into();
    report["measurement_scope"]["render_diagnostics"] = "Per-pass render spans (render_passes). They add timestamp and pipeline statistics queries to every pass, which players do not run; false (--profile-no-render-diagnostics) measures without them and leaves render_passes empty.".into();
    report["measurement_scope"]["ui_changes"] = "UI components marked changed per recorded frame (a changed Node triggers a Taffy layout pass); sources name the first client component on changed nodes, sampled every 30th frame.".into();
    let exit_status = match write_report(&run.options.report, &report) {
        Ok(()) => AppExit::Success,
        Err(error) => {
            error!("Could not write profile report: {error}");
            AppExit::error()
        }
    };
    run.written = true;
    exit.write(exit_status);
}

fn write_report(path: &Path, report: &serde_json::Value) -> io::Result<()> {
    let mut output = BufWriter::new(File::create(path)?);
    serde_json::to_writer_pretty(&mut output, report)?;
    writeln!(output)?;
    output.flush()
}
