//! Frame-rate independent elevated follow camera and shared comparison presets.

use bevy::{
    core_pipeline::tonemapping::Tonemapping, input::mouse::AccumulatedMouseScroll, prelude::*,
    window::PrimaryWindow,
};

use super::{controls::Pilot, forest::Forest, ground};

const MIN_DISTANCE: f32 = 6.0;
const MAX_DISTANCE: f32 = 20.0;
const FOV_DEGREES: f32 = 45.0;
const FOLLOW_RATE: f32 = 8.0;

struct Preset {
    name: &'static str,
    pitch: f32,
    yaw: f32,
    distance: f32,
}

const PRESETS: [Preset; 3] = [
    Preset {
        name: "A | Trail",
        pitch: 45.0,
        yaw: 45.0,
        distance: 12.0,
    },
    Preset {
        name: "B | Overlook",
        pitch: 58.0,
        yaw: 45.0,
        distance: 18.0,
    },
    Preset {
        name: "C | Close",
        pitch: 34.0,
        yaw: 30.0,
        distance: 7.5,
    },
];

#[derive(Resource)]
pub(super) struct FollowCamera {
    selected: usize,
    zoom: f32,
    pub focus: Vec3,
    pub distance: f32,
}

impl Default for FollowCamera {
    fn default() -> Self {
        Self {
            selected: 0,
            zoom: PRESETS[0].distance,
            focus: Vec3::ZERO,
            distance: PRESETS[0].distance,
        }
    }
}

impl FollowCamera {
    pub fn label(&self) -> &'static str {
        PRESETS[self.selected].name
    }

    fn position(&self) -> Vec3 {
        let preset = &PRESETS[self.selected];
        let pitch = preset.pitch.to_radians();
        let yaw = preset.yaw.to_radians();
        self.focus
            + self.zoom
                * Vec3::new(
                    yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    yaw.cos() * pitch.cos(),
                )
    }
}

#[derive(Component)]
pub(super) struct Viewport;

pub(super) fn spawn(commands: &mut Commands, forest: &Forest) {
    let rig = FollowCamera {
        focus: ground(forest, forest.start()) + Vec3::Y * 0.9,
        ..default()
    };
    let position = forest.camera_position(rig.focus, rig.position());
    commands.spawn((
        Viewport,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_DEGREES.to_radians(),
            ..default()
        }),
        Tonemapping::Linear,
        Transform::from_translation(position).looking_at(rig.focus, Vec3::Y),
    ));
    commands.insert_resource(rig);
}

pub(super) fn input(
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    mut rig: ResMut<FollowCamera>,
) {
    if !window.focused {
        return;
    }
    for (index, key) in [KeyCode::F1, KeyCode::F2, KeyCode::F3]
        .into_iter()
        .enumerate()
    {
        if keys.just_pressed(key) {
            rig.selected = index;
            rig.zoom = PRESETS[index].distance;
        }
    }
    rig.zoom = (rig.zoom * (-0.11 * scroll.delta.y.clamp(-8.0, 8.0)).exp())
        .clamp(MIN_DISTANCE, MAX_DISTANCE);
}

pub(super) fn follow(
    time: Res<Time>,
    forest: Res<Forest>,
    pilot: Single<&Transform, (With<Pilot>, Without<Viewport>)>,
    mut camera: Single<&mut Transform, With<Viewport>>,
    mut rig: ResMut<FollowCamera>,
) {
    let blend = 1.0 - (-FOLLOW_RATE * time.delta_secs()).exp();
    rig.focus = rig.focus.lerp(pilot.translation + Vec3::Y * 0.9, blend);
    let eased = camera.translation.lerp(rig.position(), blend);
    let position = forest.camera_position(rig.focus, eased);
    rig.distance = position.distance(rig.focus);
    **camera = Transform::from_translation(position).looking_at(rig.focus, Vec3::Y);
}
