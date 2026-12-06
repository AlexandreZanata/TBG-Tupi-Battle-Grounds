//! Orbit camera, light and ground reference for the lab scene.

use bevy::core_pipeline::{prepass::DepthPrepass, tonemapping::Tonemapping};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;

use super::LabOptions;
use super::subject::LabState;

#[derive(Component)]
pub(super) struct Orbit {
    yaw: f32,
    pitch: f32,
    distance: f32,
    /// A fixed Pose Lab target; otherwise the subject's chest height.
    target: Option<Vec3>,
}

pub(super) fn setup(mut commands: Commands, options: Res<LabOptions>) {
    // Provisional neutral rig: with a linear tonemapper, a lit base color stays
    // close to its authored value. ART-001 review may replace these numbers.
    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 300.0,
        ..default()
    });
    commands.insert_resource(ClearColor(Color::srgb(0.11, 0.13, 0.16)));
    let mut camera = commands.spawn((
        Camera3d::default(),
        // The default tonemapper needs LUT textures this build leaves out.
        Tonemapping::Linear,
        Orbit {
            yaw: options.camera_yaw,
            pitch: options.camera_pitch,
            distance: options.camera_distance,
            target: options.camera_target,
        },
        Transform::default(),
    ));
    if options.depth_prepass {
        // The world camera's own pair (`game::scene::antialias`): no MSAA and a depth prepass.
        camera.insert((Msaa::Off, DepthPrepass));
    }
    commands.spawn((
        DirectionalLight {
            illuminance: 2600.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.7, -0.9, 0.0)),
    ));
}

pub(super) fn orbit(
    state: Res<LabState>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut cameras: Query<(&mut Orbit, &mut Transform)>,
) {
    for (mut orbit, mut transform) in &mut cameras {
        if buttons.pressed(MouseButton::Left) {
            orbit.yaw -= motion.delta.x * 0.006;
            orbit.pitch = (orbit.pitch + motion.delta.y * 0.006).clamp(-1.45, 1.45);
        }
        orbit.distance = (orbit.distance * (1.0 - scroll.delta.y * 0.1)).clamp(0.5, 200.0);
        // Wider scenarios push the camera back so the whole grid stays in view.
        let distance = orbit.distance * (state.instances as f32).sqrt().max(1.0);
        let target = orbit.target.unwrap_or(state.focus + Vec3::Y * 1.0);
        let offset =
            Quat::from_euler(EulerRot::YXZ, orbit.yaw, -orbit.pitch, 0.0) * Vec3::Z * distance;
        *transform = Transform::from_translation(target + offset).looking_at(target, Vec3::Y);
    }
}
