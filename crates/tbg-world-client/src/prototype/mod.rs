//! Compose the self-contained offline training scene from shared presentation assets.

mod animation;
mod camera;
mod controls;
mod forest;
mod hud;
mod readiness;

pub use crate::profile::ProfileOptions;

use bevy::{asset::AssetMetaCheck, diagnostic::FrameTimeDiagnosticsPlugin, prelude::*};
use tbg_world_core::TICKS_PER_SECOND;

use crate::{assets::AssetRegistryPlugin, game};

use camera::FollowCamera;
use controls::{Pilot, Training};
use forest::Forest;

pub const TITLE: &str = "Raptor Gameplay Prototype 01";

pub fn run(
    asset_root: String,
    profile: Option<ProfileOptions>,
    resolution: (u32, u32),
    fullscreen: bool,
) -> Result<(), String> {
    let forest = Forest::load()?;
    let catalog = game::catalog::load().map_err(|_| "Gameplay catalog could not be loaded")?;
    let window = Window {
        title: TITLE.to_owned(),
        resolution: resolution.into(),
        mode: if fullscreen {
            bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Primary)
        } else {
            bevy::window::WindowMode::Windowed
        },
        // Profiling measures frame cost, not the display's refresh rate.
        present_mode: if profile.is_some() {
            bevy::window::PresentMode::AutoNoVsync
        } else {
            bevy::window::PresentMode::default()
        },
        #[cfg(target_arch = "wasm32")]
        canvas: Some("#tbg-origins".to_owned()),
        ..default()
    };

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(crate::gpu_quirks::render_plugin())
            .set(AssetPlugin {
                file_path: asset_root,
                meta_check: AssetMetaCheck::Never,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            }),
    )
    .add_plugins((
        crate::gpu_quirks::Plugin,
        AssetRegistryPlugin,
        FrameTimeDiagnosticsPlugin::default(),
    ))
    .insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
    .insert_resource(Training::new(catalog.attack().tuning()))
    .insert_resource(forest)
    .init_resource::<FollowCamera>()
    .init_resource::<hud::Overlay>()
    .add_systems(Startup, (setup, hud::setup))
    .add_systems(FixedUpdate, controls::move_pilot)
    .add_systems(
        Update,
        (
            controls::cycle_variant,
            camera::input,
            controls::interact,
            controls::pose_and_animation,
            camera::follow,
            controls::markers,
            hud::update,
        )
            .chain(),
    )
    .add_systems(
        Update,
        (
            crate::scenery::statics::load,
            crate::scenery::statics::spawn,
        )
            .chain(),
    );
    // Render diagnostics need the render sub-app that DefaultPlugins creates.
    if let Some(options) = profile {
        crate::profile::install(&mut app, "raptor-prototype", options);
        app.add_systems(Update, (readiness::mark_ready, readiness::orbit));
    }
    app.run();
    Ok(())
}

fn setup(
    mut commands: Commands,
    forest: Res<Forest>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    forest.spawn(&mut commands, &mut meshes, &mut materials);
    Pilot::spawn(&mut commands, &forest);
    camera::spawn(&mut commands, &forest);
}

fn ground(forest: &Forest, point: Vec2) -> Vec3 {
    Vec3::new(point.x, forest.height(point.x, point.y), point.y)
}
