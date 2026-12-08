//! Persistent camera and comfort settings shared by all desktop renderers.

use crate::frontier_ui as ui;
use crate::game::{
    hud::selector::Choice,
    i18n::{Locale, UiFont, ui_text_font},
    settings::{
        SettingsState,
        panel::{PointerChoice, Section},
    },
};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CameraMode {
    #[default]
    ThirdPerson,
    FirstPerson,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraPreferences {
    pub mode: CameraMode,
    pub horizontal_fov_deg: f32,
    pub sensitivity_deg: f32,
    pub pitch_down_deg: f32,
    pub pitch_up_deg: f32,
    pub smoothing_ms: f32,
    pub secondary_motion: f32,
    pub stabilization: f32,
    pub transition_ms: f32,
    /// The third-person view the player left: turned away from straight behind the explorer,
    /// above the horizon, away from it.
    pub third_yaw_deg: f32,
    pub third_pitch_deg: f32,
    pub third_distance_m: f32,
}
impl Default for CameraPreferences {
    fn default() -> Self {
        Self {
            mode: CameraMode::ThirdPerson,
            horizontal_fov_deg: 85.,
            sensitivity_deg: 0.115,
            pitch_down_deg: 73.,
            pitch_up_deg: 76.,
            smoothing_ms: 15.,
            secondary_motion: 0.18,
            stabilization: 0.78,
            transition_ms: 240.,
            third_yaw_deg: 0.,
            third_pitch_deg: super::orbit::DEFAULT_PITCH_DEG,
            third_distance_m: super::orbit::DEFAULT_DISTANCE_M,
        }
    }
}
impl CameraPreferences {
    pub fn toggle(&mut self) {
        self.mode = match self.mode {
            CameraMode::ThirdPerson => CameraMode::FirstPerson,
            CameraMode::FirstPerson => CameraMode::ThirdPerson,
        };
    }
    pub fn clamp(&mut self) {
        let defaults = Self::default();
        for (field, fallback, min, max) in [
            (
                &mut self.horizontal_fov_deg,
                defaults.horizontal_fov_deg,
                62.,
                108.,
            ),
            (
                &mut self.sensitivity_deg,
                defaults.sensitivity_deg,
                0.025,
                0.6,
            ),
            (&mut self.pitch_down_deg, defaults.pitch_down_deg, 25., 85.),
            (&mut self.pitch_up_deg, defaults.pitch_up_deg, 25., 85.),
            (&mut self.smoothing_ms, defaults.smoothing_ms, 0., 80.),
            (
                &mut self.secondary_motion,
                defaults.secondary_motion,
                0.,
                1.,
            ),
            (&mut self.stabilization, defaults.stabilization, 0., 1.),
            (&mut self.transition_ms, defaults.transition_ms, 0., 650.),
            (&mut self.third_yaw_deg, defaults.third_yaw_deg, -180., 180.),
            (
                &mut self.third_pitch_deg,
                defaults.third_pitch_deg,
                super::orbit::PITCH_DEG.0,
                super::orbit::PITCH_DEG.1,
            ),
            (
                &mut self.third_distance_m,
                defaults.third_distance_m,
                super::orbit::DISTANCE_M.0,
                super::orbit::DISTANCE_M.1,
            ),
        ] {
            *field = if field.is_finite() {
                field.clamp(min, max)
            } else {
                fallback
            };
        }
    }
}
#[derive(Component)]
pub(super) struct ModeLabel;
fn caption(s: &SettingsState) -> &'static str {
    match (s.active_locale(), s.camera.mode) {
        (Locale::PtBr, CameraMode::ThirdPerson) => "Terceira pessoa",
        (Locale::PtBr, CameraMode::FirstPerson) => "Primeira pessoa",
        (Locale::EnUs, CameraMode::ThirdPerson) => "Third person",
        (Locale::EnUs, CameraMode::FirstPerson) => "First person",
    }
}
pub(in crate::game) fn button(
    commands: &mut Commands,
    parent: Entity,
    font: &UiFont,
    s: &SettingsState,
) {
    commands
        .spawn((
            PointerChoice,
            Choice::CameraMode,
            RelativeCursorPosition::default(),
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                min_height: px(36),
                padding: UiRect::axes(px(12), px(6)),
                border: UiRect::all(px(1)),
                border_radius: ui::small_radius(),
                ..default()
            },
            BackgroundColor(ui::CARD),
            BorderColor::all(ui::BORDER),
            ChildOf(parent),
        ))
        .with_children(|p| {
            p.spawn((
                ModeLabel,
                Text::new(caption(s)),
                ui_text_font(font, ui::TEXT_SIZE),
                TextColor(ui::IVORY),
            ));
        });
}
pub(super) fn update(settings: Res<SettingsState>, mut text: Single<&mut Text, With<ModeLabel>>) {
    if settings.open && settings.section == Section::Controls {
        let desired = caption(&settings);
        if text.0 != desired {
            text.0 = desired.to_owned();
        }
    }
}
