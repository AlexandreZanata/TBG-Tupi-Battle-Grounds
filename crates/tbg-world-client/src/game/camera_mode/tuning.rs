//! A compact bilingual selector for the seven first-person comfort controls.

use super::CameraPreferences;
use crate::frontier_ui as ui;
use crate::game::{
    hud::selector::Choice,
    i18n::{Locale, UiFont, ui_text_font},
    settings::{
        SettingsState,
        panel::{PointerChoice, Section},
    },
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component)]
pub(super) struct Readout;
const EN: [&str; 8] = [
    "Horizontal FOV",
    "Sensitivity",
    "Look down",
    "Look up",
    "Look smoothing",
    "Head motion",
    "Stabilization",
    "View transition",
];
const PT: [&str; 8] = [
    "Campo de visão",
    "Sensibilidade",
    "Olhar para baixo",
    "Olhar para cima",
    "Suavização da mira",
    "Movimento da cabeça",
    "Estabilização",
    "Transição da câmera",
];
impl CameraPreferences {
    fn setting(&mut self, i: usize) -> (&mut f32, f32, &'static str) {
        match i {
            0 => (&mut self.horizontal_fov_deg, 2., "°"),
            1 => (&mut self.sensitivity_deg, 0.015, "°/px"),
            2 => (&mut self.pitch_down_deg, 3., "°"),
            3 => (&mut self.pitch_up_deg, 3., "°"),
            4 => (&mut self.smoothing_ms, 5., " ms"),
            5 => (&mut self.secondary_motion, 0.05, ""),
            6 => (&mut self.stabilization, 0.05, ""),
            _ => (&mut self.transition_ms, 20., " ms"),
        }
    }
}
pub(in crate::game) fn adjust(settings: &mut SettingsState, action: i8) {
    if action == 0 {
        settings.camera_control = (settings.camera_control + 1) % EN.len();
    } else {
        let (v, step, _) = settings.camera.setting(settings.camera_control);
        *v += step * f32::from(action);
        settings.camera.clamp();
    }
}
fn label(settings: &SettingsState) -> String {
    let i = settings.camera_control;
    let label = if settings.active_locale() == Locale::PtBr {
        PT[i]
    } else {
        EN[i]
    };
    let mut p = settings.camera;
    let (v, _, unit) = p.setting(i);
    let value = match i {
        1 => format!("{v:.3}"),
        5 | 6 => format!("{:.0}%", *v * 100.),
        _ => format!("{v:.0}"),
    };
    format!("{label}   {value}{unit}  ›")
}
pub(in crate::game) fn row(
    commands: &mut Commands,
    parent: Entity,
    font: &UiFont,
    settings: &SettingsState,
) {
    let row = commands
        .spawn((
            Node {
                column_gap: px(6),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    for action in [0, -1, 1] {
        let button = commands
            .spawn((
                PointerChoice,
                Choice::CameraAdjust(action),
                RelativeCursorPosition::default(),
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    min_width: px(if action == 0 { 235. } else { 36. }),
                    min_height: px(36),
                    padding: UiRect::axes(px(12), px(6)),
                    border: UiRect::all(px(1)),
                    border_radius: ui::small_radius(),
                    ..default()
                },
                BorderColor::all(ui::BORDER),
                BackgroundColor(ui::CARD),
                ChildOf(row),
            ))
            .id();
        let mut text = commands.spawn((
            Text::new(match action {
                0 => label(settings),
                -1 => "−".into(),
                _ => "+".into(),
            }),
            ui_text_font(font, ui::TEXT_SIZE),
            TextColor(ui::IVORY),
            ChildOf(button),
        ));
        if action == 0 {
            text.insert(Readout);
        }
    }
}
pub(super) fn update(settings: Res<SettingsState>, mut text: Single<&mut Text, With<Readout>>) {
    if settings.open && settings.section == Section::Controls {
        let copy = label(&settings);
        if text.0 != copy {
            text.0 = copy;
        }
    }
}
