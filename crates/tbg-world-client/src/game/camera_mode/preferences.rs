//! Persistent camera and comfort settings shared by all desktop renderers.

use crate::game::{
    hud::{selector::Choice, theme},
    i18n::{Locale, UiFont, ui_text_font},
    settings::SettingsState,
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
pub(super) struct ModeButton;
#[derive(Component)]
pub(super) struct ModeLabel;
fn caption(s: &SettingsState) -> &'static str {
    match (s.active_locale(), s.camera.mode) {
        (Locale::PtBr, CameraMode::ThirdPerson) => "Câmera · Terceira [V]",
        (Locale::PtBr, CameraMode::FirstPerson) => "Câmera · Primeira [V]",
        (Locale::EnUs, CameraMode::ThirdPerson) => "Camera · Third [V]",
        (Locale::EnUs, CameraMode::FirstPerson) => "Camera · First [V]",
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
            ModeButton,
            Choice::CameraMode,
            RelativeCursorPosition::default(),
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(7), px(5)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(theme::CARD_BG),
            BorderColor::all(theme::PANEL_BORDER),
            ChildOf(parent),
        ))
        .with_children(|p| {
            p.spawn((
                ModeLabel,
                Text::new(caption(s)),
                ui_text_font(font, 11.5),
                TextColor(theme::TEXT_IVORY),
            ));
        });
}
pub(super) fn update(
    mouse: Res<ButtonInput<MouseButton>>,
    mut settings: ResMut<SettingsState>,
    control: Single<&RelativeCursorPosition, With<ModeButton>>,
    mut text: Single<&mut Text, With<ModeLabel>>,
) {
    if !settings.open {
        return;
    }
    if mouse.just_pressed(MouseButton::Left) && control.cursor_over() {
        settings.camera.toggle();
        crate::game::settings::storage::save(&settings);
    }
    let desired = caption(&settings);
    if text.0 != desired {
        text.0 = desired.to_owned();
    }
}
