//! Compose the self-contained offline training scene from shared presentation assets.

mod animation;
mod camera;
mod controls;
mod forest;
mod hud;

use bevy::{asset::AssetMetaCheck, diagnostic::FrameTimeDiagnosticsPlugin, prelude::*};
use tbg_world_core::TICKS_PER_SECOND;

use crate::{assets::AssetRegistryPlugin, game};

use camera::FollowCamera;
use controls::{Pilot, Training};
use forest::Forest;

pub const TITLE: &str = "Raptor Gameplay Prototype 01";

pub fn run(asset_root: String) -> Result<(), String> {
    let forest = Forest::load()?;
    let catalog = game::catalog::load().map_err(|_| "Gameplay catalog could not be loaded")?;
    let window = Window {
        title: TITLE.to_owned(),
        resolution: (1280, 720).into(),
        #[cfg(target_arch = "wasm32")]
        canvas: Some("#tbg-origins".to_owned()),
        ..default()
    };

    App::new()
        .add_plugins(
            DefaultPlugins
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
        .add_plugins((AssetRegistryPlugin, FrameTimeDiagnosticsPlugin::default()))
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
        .add_systems(PostUpdate, forest::apply_presentation)
        .run();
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
