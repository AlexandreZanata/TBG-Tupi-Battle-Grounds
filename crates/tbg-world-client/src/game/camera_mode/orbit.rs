//! Third-person view: the camera stands behind the explorer and looks ahead (`chase`), the right
//! button drags the view around the explorer from there, the wheel moves the camera closer or
//! further and Home restores the default. A right click that does not move is still the move
//! command, so the command fires on release and only when no drag happened.

use super::{CameraPreferences, Look};
use crate::game::{interfaces::InterfaceFocus, settings::SettingsState};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};

/// Pointer travel, in pixels, past which a right press is a drag and no longer a click.
const DRAG_PX: f32 = 6.;
/// How long the view rests before the new angle is written to the settings file.
const SETTLE_SECONDS: f32 = 1.0;
/// Camera height above the horizon, in degrees, and distance from the explorer, in metres.
pub(super) const PITCH_DEG: (f32, f32) = (12., 80.);
pub(super) const DISTANCE_M: (f32, f32) = (5., 26.);
/// The default chase: low enough to see what lies ahead of the explorer, close enough to read it.
pub(in crate::game) const DEFAULT_PITCH_DEG: f32 = 27.;
pub(in crate::game) const DEFAULT_DISTANCE_M: f32 = 10.5;
/// How far the camera looks ahead of the explorer, as a share of its distance: the explorer sits
/// low in the frame and the ground in front of the mount fills it.
pub(super) const LEAD: f32 = 0.28;
/// Wheel notches to metres: each notch scales the distance by this exponent.
const ZOOM_PER_NOTCH: f32 = 0.09;

/// What the third-person camera looks like now. The saved copy lives in `CameraPreferences`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Orbit {
    /// Radians the player turned the camera away from straight behind the explorer; 0 is the
    /// default view, looking where the explorer faces.
    pub yaw: f32,
    /// Radians above the horizon.
    pub pitch: f32,
    pub distance: f32,
    /// Pointer travel of a right press that began on the world, while it is held.
    press: Option<f32>,
    dragging: bool,
    /// Where straight behind the explorer is, trailing the heading (`chase::update`), in the
    /// radians `avatar::follow_transform_with` takes. Never saved: it is the explorer's own turn.
    base: f32,
    /// `base` has been placed behind the explorer at least once.
    aligned: bool,
    /// Home asked for the camera to swing back behind the explorer, moving or not.
    recentring: bool,
    /// A right click that stayed put was released this frame.
    clicked: bool,
    /// Seconds (`Time::elapsed_secs`) of the last change not yet written to the settings.
    dirty: Option<f32>,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.,
            pitch: DEFAULT_PITCH_DEG.to_radians(),
            distance: DEFAULT_DISTANCE_M,
            press: None,
            dragging: false,
            base: 0.,
            aligned: false,
            recentring: false,
            clicked: false,
            dirty: None,
        }
    }
}

/// What one frame of the pointer did, for the orbit to read.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pointer {
    /// The right button went down this frame over the world, not over an interface.
    pub pressed: bool,
    pub held: bool,
    pub released: bool,
    pub delta: Vec2,
}

impl Orbit {
    pub(in crate::game) fn from_preferences(prefs: &CameraPreferences) -> Self {
        Self {
            yaw: prefs.third_yaw_deg.to_radians(),
            pitch: prefs.third_pitch_deg.to_radians(),
            distance: prefs.third_distance_m,
            ..default()
        }
    }

    pub(super) fn store(&self, prefs: &mut CameraPreferences) {
        prefs.third_yaw_deg = self.yaw.to_degrees();
        prefs.third_pitch_deg = self.pitch.to_degrees();
        prefs.third_distance_m = self.distance;
        prefs.clamp();
    }

    /// A right click that stayed put was released this frame: the move command.
    pub(in crate::game) fn clicked(&self) -> bool {
        self.clicked
    }

    pub(super) fn dragging(&self) -> bool {
        self.dragging
    }

    /// The camera's yaw in the world: behind the explorer, then the player's own turn.
    pub(in crate::game) fn view_yaw(&self) -> f32 {
        wrap(self.base + self.yaw)
    }

    /// Follows one frame of the right button. Dragging turns the view; a release without a drag
    /// is a click; either ends the press.
    pub(super) fn track(&mut self, pointer: Pointer, sensitivity: f32, now: f32) {
        self.clicked = false;
        if pointer.pressed {
            self.press = Some(0.);
            self.dragging = false;
            // The press frame carries the pointer's way to the button, not a drag; a press and
            // a release inside one frame is still a click.
            if pointer.released {
                self.clicked = true;
                self.press = None;
            }
            return;
        }
        let Some(travel) = self.press.as_mut() else {
            return;
        };
        if pointer.released {
            self.clicked = !self.dragging;
            self.press = None;
            self.dragging = false;
            return;
        }
        if !pointer.held {
            self.press = None;
            self.dragging = false;
            return;
        }
        *travel += pointer.delta.length();
        self.dragging |= *travel > DRAG_PX;
        if self.dragging && pointer.delta != Vec2::ZERO {
            // The view follows the hand: dragging right turns the camera to the right.
            self.yaw = wrap(self.yaw - pointer.delta.x * sensitivity);
            self.pitch = (self.pitch + pointer.delta.y * sensitivity)
                .clamp(PITCH_DEG.0.to_radians(), PITCH_DEG.1.to_radians());
            self.dirty = Some(now);
        }
    }

    /// Wheel notches, positive away from the user, bring the camera closer.
    pub(super) fn zoom(&mut self, notches: f32, now: f32) {
        if notches == 0. {
            return;
        }
        self.distance =
            (self.distance * (-notches * ZOOM_PER_NOTCH).exp()).clamp(DISTANCE_M.0, DISTANCE_M.1);
        self.dirty = Some(now);
    }

    pub(super) fn reset(&mut self, now: f32) {
        let held = (self.press, self.dragging, self.base, self.aligned);
        *self = Self::default();
        (self.press, self.dragging, self.base, self.aligned) = held;
        self.recentring = true;
        self.dirty = Some(now);
    }

    /// The change has rested long enough to be written down, once.
    pub(super) fn settled(&self, now: f32) -> bool {
        self.dirty.is_some_and(|at| now - at >= SETTLE_SECONDS) && self.press.is_none()
    }

    /// Moves the camera's base toward `target` (straight behind the explorer) by `blend` of the
    /// way, or all of it for a cut. A Home recentring ends once the camera is behind the explorer.
    pub(super) fn follow(&mut self, target: f32, blend: f32) {
        let gap = wrap(target - self.base);
        self.base = if blend >= 1. {
            wrap(target)
        } else {
            wrap(self.base + gap * blend)
        };
        self.aligned = true;
        if self.recentring && wrap(target - self.base).abs() < 0.02 {
            self.recentring = false;
        }
    }

    pub(super) fn base_yaw(&self) -> f32 {
        self.base
    }

    pub(super) fn is_recentring(&self) -> bool {
        self.recentring
    }

    pub(super) fn is_aligned(&self) -> bool {
        self.aligned
    }

    pub(super) fn saved(&mut self) {
        self.dirty = None;
    }

    pub(super) fn unsaved(&self) -> bool {
        self.dirty.is_some()
    }
}

fn wrap(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Movement keys turned by the camera's yaw into the authority's steering vector: W goes where
/// the camera looks. Facing north they pass through unchanged.
pub(super) fn steer(yaw: f32, keys: (i8, i8)) -> (i8, i8) {
    if keys == (0, 0) || yaw.abs() < 1e-4 {
        return keys;
    }
    let world = Quat::from_rotation_y(yaw) * Vec3::new(f32::from(keys.0), 0., f32::from(keys.1));
    let max = world.x.abs().max(world.z.abs()).max(0.001);
    (
        (world.x / max * 127.).round() as i8,
        (world.z / max * 127.).round() as i8,
    )
}

pub(super) fn load(settings: Res<SettingsState>, mut look: ResMut<Look>) {
    look.orbit = Orbit::from_preferences(&settings.camera);
}

/// Reads the pointer once per frame. Runs after the first-person controls so `look.first` is
/// this frame's, and before every system that reads a right click.
#[allow(clippy::too_many_arguments)]
pub(super) fn sample(
    time: Res<Time<Real>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    window: Single<&Window, With<PrimaryWindow>>,
    interface: Res<InterfaceFocus>,
    settings: Res<SettingsState>,
    panels: Query<(&RelativeCursorPosition, &ComputedNode, &InheritedVisibility)>,
    mut look: ResMut<Look>,
) {
    let now = time.elapsed_secs();
    let live = window.focused && !look.first && !interface.open && !settings.open;
    let over_ui = || {
        panels.iter().any(|(cursor, node, visibility)| {
            visibility.get() && !node.is_empty() && cursor.cursor_over()
        })
    };
    let notches: f32 = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / 40.,
        })
        .sum();
    let orbit = &mut look.orbit;
    if !live {
        // Losing the view ends a press without a click.
        orbit.track(Pointer::default(), 0., now);
        return;
    }
    let pointer = Pointer {
        pressed: mouse.just_pressed(MouseButton::Right) && !over_ui(),
        held: mouse.pressed(MouseButton::Right),
        released: mouse.just_released(MouseButton::Right),
        delta: motion.delta,
    };
    orbit.track(pointer, settings.camera.sensitivity_deg.to_radians(), now);
    if notches != 0. && !over_ui() {
        orbit.zoom(notches, now);
    }
    if keys.just_pressed(KeyCode::Home) {
        orbit.reset(now);
    }
}

/// Writes the settled view to the settings file: once per rest, never while the hand is on it.
pub(super) fn persist(
    time: Res<Time<Real>>,
    mut look: ResMut<Look>,
    mut settings: ResMut<SettingsState>,
) {
    if !look.orbit.unsaved() || !look.orbit.settled(time.elapsed_secs()) {
        return;
    }
    let orbit = look.orbit;
    orbit.store(&mut settings.camera);
    crate::game::settings::storage::save(&settings);
    look.orbit.saved();
}

#[cfg(test)]
mod tests;
