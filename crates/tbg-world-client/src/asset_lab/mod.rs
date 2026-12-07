//! Asset Lab: a local, offline viewer for every registry asset (AF09).
//!
//! It never connects to a server and owns no gameplay state. Keys:
//! Up/Down asset, Left/Right animation, Space pause, R restart, +/- speed,
//! K skeleton, O sockets, V wireframe, L LOD, I instances, E attach probe, F12 capture.

mod camera;
mod capture;
pub mod look;
mod overlay;
mod panel;
mod subject;
pub mod wear;

use std::path::PathBuf;

use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;

use crate::assets::AssetId;

/// Instance counts offered by the lab. Counts above the interactive ceiling
/// need `--allow-large-scenario` because they are capacity runs (AF09).
pub const SCENARIOS: [usize; 8] = [1, 10, 25, 50, 100, 200, 300, 500];
pub const INTERACTIVE_CEILING: usize = 50;

/// Launch options parsed from the command line.
#[derive(Resource, Clone, Debug)]
pub struct LabOptions {
    pub asset: Option<AssetId>,
    pub animation: Option<String>,
    pub instances: usize,
    /// Attach the selected weapon to every instance and measure the gameplay off-hand solver.
    pub profile_grip: bool,
    pub show_skeleton: bool,
    pub show_sockets: bool,
    pub show_wireframe: bool,
    /// Simulated authoritative pose: centimeters on the C004 plane and a C007 facing index.
    pub position_cm: (i32, i32),
    pub facing: u8,
    /// `(socket key, asset)` attached to the subject after it is ready.
    pub attach: Option<(String, AssetId)>,
    pub capture: Option<PathBuf>,
    pub report: Option<PathBuf>,
    pub capture_after_seconds: f32,
    /// Hide the text panel so a capture shows the whole model.
    pub hide_panel: bool,
    pub camera_distance: f32,
    /// Grid spacing between instances: small for a concentrated crowd,
    /// large for a distributed one (SR09).
    pub spacing_m: f32,
    /// Pose Lab framing: the orbit target (default the subject's chest) and angles in radians.
    pub camera_target: Option<Vec3>,
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    /// Pose Lab: freeze the attached weapon at `aim:SECONDS`, `release:T` or `reload:T`.
    pub stroke: Option<String>,
    /// Pose Lab: hold both hands in a named `hands.json` pose.
    pub hand_pose: Option<String>,
    /// Pose Lab: the frozen stroke aims this far above the horizon (radians).
    pub aim_pitch: f32,
    /// Pose Lab: seat the subject on this mount, with its fitted saddle, as play does.
    pub mount: Option<AssetId>,
    /// Pose Lab seated: keep the support hand off the saddle horn, to show the clip alone.
    pub bare_offhand: bool,
    /// Pose Lab: draw the clearance capsules, the saddle horn and the support hand's goal.
    pub show_volumes: bool,
    /// Pose Lab: let go of the frozen stroke after this many settled seconds (a fade to rest).
    pub rest_after: Option<f32>,
    /// Pose Lab standing: drive the subject's arms and weapon as play does on foot (rest carry,
    /// support hand, gait from `--animation`).
    pub play: bool,
    /// Pose Lab: record one compact pose sample per frame in the report (`motion.trace`).
    pub trace_frames: bool,
    /// Pose Lab: a scripted sequence of clip, gait and stroke changes (`game::lab_timeline`).
    pub timeline: Option<String>,
    /// ADR-0047: the recipe the parametric family's instances wear.
    pub look: Option<look::LabLook>,
    /// ADR-0056: the pieces they wear over it.
    pub wear: Option<wear::LabWear>,
    /// The graphics profile whose texture filtering the lab applies (`--detail`).
    pub(crate) detail: Option<crate::game::settings::quality::Detail>,
    /// Render through the depth prepass every world camera profile runs (`--depth-prepass`), so a
    /// material whose prepass and main pass disagree shows in the lab as it does in play.
    pub depth_prepass: bool,
}

impl Default for LabOptions {
    fn default() -> Self {
        Self {
            asset: None,
            animation: None,
            instances: 1,
            profile_grip: false,
            show_skeleton: false,
            show_sockets: false,
            show_wireframe: false,
            position_cm: (0, 0),
            facing: 0,
            attach: None,
            capture: None,
            report: None,
            capture_after_seconds: 1.5,
            hide_panel: false,
            camera_distance: 5.5,
            spacing_m: 2.5,
            camera_target: None,
            camera_yaw: 0.6,
            camera_pitch: 0.35,
            stroke: None,
            hand_pose: None,
            aim_pitch: 0.0,
            mount: None,
            bare_offhand: false,
            show_volumes: false,
            rest_after: None,
            play: false,
            trace_frames: false,
            timeline: None,
            look: None,
            wear: None,
            detail: None,
            depth_prepass: false,
        }
    }
}

impl LabOptions {
    /// `--detail low|medium|high|ultra`: the graphics profile the lab runs under. Only the
    /// profile's texture filtering reaches a lab subject; world dressing and atmosphere do not.
    pub fn set_detail(&mut self, text: &str) -> Result<(), String> {
        use crate::game::settings::quality::Detail;
        self.detail = Some(match text {
            "low" => Detail::Low,
            "medium" => Detail::Medium,
            "high" => Detail::High,
            "ultra" => Detail::Ultra,
            _ => return Err("--detail expects low, medium, high or ultra".to_owned()),
        });
        Ok(())
    }
}

pub struct AssetLabPlugin {
    pub options: LabOptions,
}

impl Plugin for AssetLabPlugin {
    fn build(&self, app: &mut App) {
        if self.options.profile_grip
            || self.options.hand_pose.is_some()
            || self.options.mount.is_some()
            || self.options.play
        {
            crate::game::lab_motion::install(app, &self.options);
        }
        if self.options.show_volumes {
            crate::game::lab_volumes::install(app);
        }
        if let Some(detail) = self.options.detail {
            let mut settings = crate::game::settings::SettingsState::default();
            settings.detail = detail;
            app.insert_resource(settings);
        }
        app.insert_resource(self.options.clone())
            .insert_resource(subject::LabState::from_options(&self.options))
            .add_plugins(FrameTimeDiagnosticsPlugin::default())
            .init_gizmo_group::<overlay::OnTop>()
            .add_systems(Startup, (camera::setup, panel::setup, overlay::setup))
            .add_systems(
                Update,
                (
                    subject::sync_selection,
                    subject::keyboard,
                    subject::respawn_subjects,
                    subject::drive_animation,
                    subject::measure,
                    subject::rest,
                    camera::orbit,
                    overlay::draw,
                    overlay::draw_wireframe,
                    panel::refresh,
                    capture::run,
                )
                    .chain(),
            );
    }
}
