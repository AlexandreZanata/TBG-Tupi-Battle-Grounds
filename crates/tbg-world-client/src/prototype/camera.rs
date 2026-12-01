//! Frame-rate independent elevated follow camera and shared comparison presets.
//!
//! SR04 (docs/sr/phases/SR04-CAMERA-AND-COMPOSITION.md): the rig eases focus,
//! yaw, pitch and zoom with exponential rates, leads slightly along the
//! pilot's facing, cuts in at once when the view is blocked and eases back
//! out, and limits draw distance with haze. The camera only frames what the
//! scene already shows; it can never reveal entities the scene does not hold.

use std::f32::consts::FRAC_PI_4;

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    window::PrimaryWindow,
};

use super::{controls::Pilot, forest::Forest, ground};

const MIN_DISTANCE: f32 = 6.0;
const MAX_DISTANCE: f32 = 20.0;
const MIN_PITCH: f32 = 24.0;
const MAX_PITCH: f32 = 64.0;
const FOV_DEGREES: f32 = 45.0;
const FOCUS_HEIGHT: f32 = 1.05;
const FOLLOW_RATE: f32 = 8.0;
const ORBIT_RATE: f32 = 10.0;
const ZOOM_RATE: f32 = 9.0;
const EASE_OUT_RATE: f32 = 2.5;
const LOOK_AHEAD: f32 = 1.1;
const WALK_SPEED: f32 = 1.4;
const KEY_YAW_DEGREES_PER_SECOND: f32 = 95.0;
const DRAG_DEGREES_PER_PIXEL: f32 = 0.22;
/// Far plane: nothing beyond this distance is drawn.
const DRAW_DISTANCE: f32 = 150.0;
pub(super) const HAZE: Color = Color::srgb(0.63, 0.72, 0.70);
const HAZE_START: f32 = 38.0;
const HAZE_END: f32 = 125.0;

struct Preset {
    name: &'static str,
    pitch: f32,
    yaw: f32,
    distance: f32,
}

/// SR04 revision of the three prototype presets (previously 45/45/12,
/// 58/45/18 and 34/30/7.5): A frames the mount and the ground ahead as an
/// elevated third-person view, B keeps the tactical overlook, C is close review.
const PRESETS: [Preset; 3] = [
    Preset {
        name: "A | Trail",
        pitch: 38.0,
        yaw: 45.0,
        distance: 10.5,
    },
    Preset {
        name: "B | Overlook",
        pitch: 55.0,
        yaw: 45.0,
        distance: 17.0,
    },
    Preset {
        name: "C | Close",
        pitch: 28.0,
        yaw: 30.0,
        distance: 7.0,
    },
];

#[derive(Resource)]
pub(super) struct FollowCamera {
    selected: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    target_yaw: f32,
    target_pitch: f32,
    target_zoom: f32,
    clearance: f32,
    pub focus: Vec3,
    pub distance: f32,
}

impl Default for FollowCamera {
    fn default() -> Self {
        let preset = &PRESETS[0];
        Self {
            selected: 0,
            yaw: preset.yaw,
            pitch: preset.pitch,
            zoom: preset.distance,
            target_yaw: preset.yaw,
            target_pitch: preset.pitch,
            target_zoom: preset.distance,
            clearance: preset.distance,
            focus: Vec3::ZERO,
            distance: preset.distance,
        }
    }
}

impl FollowCamera {
    pub fn label(&self) -> &'static str {
        PRESETS[self.selected].name
    }

    /// Yaw snapped to the eight movement sectors, for camera-relative input.
    pub fn movement_yaw(&self) -> f32 {
        (self.yaw.to_radians() / FRAC_PI_4).round() * FRAC_PI_4
    }

    /// Turn the camera heading by `degrees` (scripted profiling orbit).
    pub fn orbit(&mut self, degrees: f32) {
        self.target_yaw += degrees;
    }

    pub fn yaw_degrees(&self) -> f32 {
        self.yaw.rem_euclid(360.0)
    }

    pub fn pitch_degrees(&self) -> f32 {
        self.pitch
    }

    fn offset(&self, distance: f32) -> Vec3 {
        let pitch = self.pitch.to_radians();
        let yaw = self.yaw.to_radians();
        distance
            * Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                yaw.cos() * pitch.cos(),
            )
    }

    fn select(&mut self, index: usize) {
        let preset = &PRESETS[index];
        self.selected = index;
        // Turn the short way round to the preset heading.
        let delta = (preset.yaw - self.target_yaw + 180.0).rem_euclid(360.0) - 180.0;
        self.target_yaw += delta;
        self.target_pitch = preset.pitch;
        self.target_zoom = preset.distance;
    }
}

#[derive(Component)]
pub(super) struct Viewport;

pub(super) fn spawn(commands: &mut Commands, forest: &Forest) {
    let mut rig = FollowCamera {
        focus: ground(forest, forest.start()) + Vec3::Y * FOCUS_HEIGHT,
        ..default()
    };
    let position = forest.camera_position(rig.focus, rig.focus + rig.offset(rig.zoom));
    rig.clearance = position.distance(rig.focus);
    commands.spawn((
        Viewport,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_DEGREES.to_radians(),
            far: DRAW_DISTANCE,
            ..default()
        }),
        DistanceFog {
            color: HAZE,
            falloff: FogFalloff::Linear {
                start: HAZE_START,
                end: HAZE_END,
            },
            ..default()
        },
        Tonemapping::Linear,
        Transform::from_translation(position).looking_at(rig.focus, Vec3::Y),
    ));
    commands.insert_resource(rig);
}

pub(super) fn input(
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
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
            rig.select(index);
        }
    }
    let turn =
        f32::from(i8::from(keys.pressed(KeyCode::KeyE)) - i8::from(keys.pressed(KeyCode::KeyQ)));
    rig.target_yaw += turn * KEY_YAW_DEGREES_PER_SECOND * time.delta_secs();
    if buttons.pressed(MouseButton::Right) {
        rig.target_yaw -= motion.delta.x * DRAG_DEGREES_PER_PIXEL;
        rig.target_pitch = (rig.target_pitch + motion.delta.y * DRAG_DEGREES_PER_PIXEL)
            .clamp(MIN_PITCH, MAX_PITCH);
    }
    rig.target_zoom = (rig.target_zoom * (-0.11 * scroll.delta.y.clamp(-8.0, 8.0)).exp())
        .clamp(MIN_DISTANCE, MAX_DISTANCE);
}

/// Exponential approach: the same result for any split of the same elapsed time.
fn approach(current: f32, target: f32, rate: f32, delta: f32) -> f32 {
    current + (target - current) * (1.0 - (-rate * delta).exp())
}

pub(super) fn follow(
    time: Res<Time>,
    forest: Res<Forest>,
    pilot: Single<(&Transform, &Pilot), Without<Viewport>>,
    mut camera: Single<&mut Transform, With<Viewport>>,
    mut rig: ResMut<FollowCamera>,
) {
    let delta = time.delta_secs();
    let (pilot_transform, pilot) = *pilot;
    let heading = pilot_transform.rotation * Vec3::Z;
    let lead = heading * LOOK_AHEAD * (pilot.speed / WALK_SPEED).clamp(0.0, 1.0);
    let wanted_focus = pilot_transform.translation + Vec3::Y * FOCUS_HEIGHT + lead;
    rig.focus = rig
        .focus
        .lerp(wanted_focus, 1.0 - (-FOLLOW_RATE * delta).exp());
    rig.yaw = approach(rig.yaw, rig.target_yaw, ORBIT_RATE, delta);
    rig.pitch = approach(rig.pitch, rig.target_pitch, ORBIT_RATE, delta);
    rig.zoom = approach(rig.zoom, rig.target_zoom, ZOOM_RATE, delta);

    // Occluders cut the camera in at once; it eases back out when clear.
    let desired = rig.focus + rig.offset(rig.zoom);
    let open = forest
        .camera_position(rig.focus, desired)
        .distance(rig.focus);
    rig.clearance = if open < rig.clearance {
        open
    } else {
        approach(rig.clearance, open, EASE_OUT_RATE, delta)
    };
    rig.distance = rig.clearance;
    let position = rig.focus + rig.offset(rig.clearance);
    **camera = Transform::from_translation(position).looking_at(rig.focus, Vec3::Y);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_yaw_snaps_to_the_eight_facings() {
        let mut rig = FollowCamera::default();
        rig.yaw = 44.0;
        assert!((rig.movement_yaw() - FRAC_PI_4).abs() < 1e-6);
        rig.yaw = 100.0;
        assert!((rig.movement_yaw() - 2.0 * FRAC_PI_4).abs() < 1e-6);
    }

    #[test]
    fn easing_is_independent_of_frame_rate() {
        let results: Vec<f32> = [10, 60, 240]
            .into_iter()
            .map(|steps| {
                (0..steps).fold(0.0, |value, _| {
                    approach(value, 1.0, 8.0, 1.0 / steps as f32)
                })
            })
            .collect();
        for value in &results {
            assert!((value - results[0]).abs() < 1e-4 && *value < 1.0);
        }
    }
}
