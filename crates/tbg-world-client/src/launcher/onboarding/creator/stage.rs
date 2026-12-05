//! The portrait while creating: dragging turns it, the wheel zooms, the view buttons pick a side
//! or the face, and [`mirror`] eases all of it into the menu scene's [`PortraitLook`].

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};

use tbg_world_core::CharacterAppearance;

use crate::{
    launcher::{
        Choice,
        form::{Form, Page},
    },
    menu_scene::{Framing, PortraitLook},
};

/// The toolbar drawn over the portrait; presses on it never turn the portrait.
#[derive(Component)]
pub(in crate::launcher) struct StageControls;

/// The view buttons over the portrait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::launcher) enum View {
    Front,
    Side,
    Back,
    Face,
    FullBody,
}

/// How the creator asks the portrait to be shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::launcher) struct Stage {
    /// Requested turn in radians, wrapped to (-π, π]; the portrait eases towards it.
    pub(in crate::launcher) yaw: f32,
    pub(in crate::launcher) zoom: f32,
    pub(in crate::launcher) framing: Framing,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            yaw: 0.,
            zoom: 1.,
            framing: Framing::FullBody,
        }
    }
}

impl Stage {
    /// Applies a view button; returns true so the toolbar redraws its highlight.
    pub(in crate::launcher) fn show(&mut self, view: View) -> bool {
        match view {
            View::Front => self.yaw = 0.,
            // A second press shows the other profile.
            View::Side if (self.yaw - FRAC_PI_2).abs() < 0.01 => self.yaw = -FRAC_PI_2,
            View::Side => self.yaw = FRAC_PI_2,
            View::Back => self.yaw = PI,
            View::Face | View::FullBody => {
                self.framing = if view == View::Face {
                    Framing::Face
                } else {
                    Framing::FullBody
                };
                self.zoom = 1.;
            }
        }
        true
    }

    fn turn(&mut self, radians: f32) {
        self.yaw = wrap(self.yaw + radians);
    }

    fn zoom_by(&mut self, delta: f32) {
        self.zoom = (self.zoom + delta).clamp(PortraitLook::MIN_ZOOM, PortraitLook::MAX_ZOOM);
    }
}

/// The share of the window, from the left, that shows the portrait and accepts turning; the
/// account panel starts to its right.
const STAGE_FRACTION: f32 = 0.5;
const TURN_PER_PIXEL: f32 = 0.012;
const ZOOM_PER_LINE: f32 = 0.06;
const ZOOM_PER_PIXEL: f32 = 0.002;
/// Per-second approach rate of the shown turn towards the requested one.
const EASE: f32 = 14.;

/// Turns the portrait while the left button drags from its side of the window, and zooms with
/// the wheel over it. Controls drawn over the portrait keep their clicks.
pub(in crate::launcher) fn steer(
    window: Single<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    controls: Query<&RelativeCursorPosition, Or<(With<Choice>, With<StageControls>)>>,
    mut form: ResMut<Form>,
    mut grip: Local<Option<f32>>,
) {
    let zoom = wheel_lines(&mut wheel);
    if form.page != Page::OnboardExplorer || !window.focused {
        *grip = None;
        return;
    }
    let cursor = window.cursor_position();
    let over_stage = cursor.is_some_and(|at| at.x < window.width() * STAGE_FRACTION)
        && !controls.iter().any(RelativeCursorPosition::cursor_over);
    if over_stage && zoom != 0. {
        // Rolling forward brings the camera closer.
        form.onboarding.creator.stage.zoom_by(-zoom);
    }
    let held = hold(*grip, &mouse, cursor, over_stage);
    if let (Some(last), Some(at)) = (held, cursor)
        && at.x != last
    {
        form.onboarding
            .creator
            .stage
            .turn((at.x - last) * TURN_PER_PIXEL);
    }
    *grip = held.map(|last| cursor.map_or(last, |at| at.x));
}

/// The pointer's last x while a turn is held: a press over the stage starts it, and it then
/// follows the pointer anywhere until the button is released.
fn hold(
    grip: Option<f32>,
    mouse: &ButtonInput<MouseButton>,
    cursor: Option<Vec2>,
    over_stage: bool,
) -> Option<f32> {
    if !mouse.pressed(MouseButton::Left) {
        return None;
    }
    if mouse.just_pressed(MouseButton::Left) && over_stage {
        return cursor.map(|at| at.x);
    }
    grip
}

fn wheel_lines(wheel: &mut MessageReader<MouseWheel>) -> f32 {
    wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y * ZOOM_PER_LINE,
            MouseScrollUnit::Pixel => event.y * ZOOM_PER_PIXEL,
        })
        .sum()
}

/// Dresses the portrait in the creator's look on every onboarding page and in the signed-in
/// account's recorded look on the menu pages; otherwise it keeps the roster portrait
/// (`look: None`).
pub(in crate::launcher) fn mirror(
    time: Res<Time>,
    form: Res<Form>,
    mut portrait: ResMut<PortraitLook>,
) {
    let target = wanted(&form);
    let blend = 1. - (-EASE * time.delta_secs()).exp();
    let yaw = ease_angle(portrait.yaw, target.yaw, blend);
    portrait.set_if_neq(PortraitLook { yaw, ..target });
}

fn wanted(form: &Form) -> PortraitLook {
    let creator = &form.onboarding.creator;
    match form.page {
        Page::OnboardExplorer => PortraitLook {
            look: Some(creator.shown()),
            yaw: creator.stage.yaw,
            zoom: creator.stage.zoom,
            framing: creator.stage.framing,
        },
        // The starter pages keep showing who is being created (the receipt, who was recorded),
        // in the default framing.
        page if page.onboarding() => PortraitLook {
            look: Some(stored(form).unwrap_or(*creator.recipe())),
            ..default()
        },
        Page::Home | Page::Session | Page::Settings if form.signed_in => PortraitLook {
            look: stored(form),
            ..default()
        },
        _ => PortraitLook::default(),
    }
}

/// The account's recorded look, once a reply (or the cached copy) reports one.
fn stored(form: &Form) -> Option<CharacterAppearance> {
    form.onboarding
        .identity
        .and_then(|identity| identity.stored)
        .map(|(_, recipe)| recipe)
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// Moves along the shorter arc and settles exactly on the target.
fn ease_angle(current: f32, target: f32, blend: f32) -> f32 {
    let delta = wrap(target - current);
    if delta.abs() < 0.001 {
        target
    } else {
        current + delta * blend
    }
}
