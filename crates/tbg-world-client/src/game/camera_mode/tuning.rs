//! A compact bilingual selector for the seven first-person comfort controls.

use super::CameraPreferences;
use crate::game::{
    hud::{selector::Choice, theme},
    i18n::{Locale, UiFont, ui_text_font},
    settings::SettingsState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component)]
pub(super) struct Control(i8);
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
                Control(action),
                Choice::CameraAdjust(action),
                RelativeCursorPosition::default(),
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    min_width: px(if action == 0 { 203. } else { 33. }),
                    padding: UiRect::axes(px(8), px(4)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BorderColor::all(theme::PANEL_BORDER),
                BackgroundColor(theme::CARD_BG),
                ChildOf(row),
            ))
            .id();
        let mut text = commands.spawn((
            Text::new(match action {
                0 => label(settings),
                -1 => "−".into(),
                _ => "+".into(),
            }),
            ui_text_font(font, 11.5),
            TextColor(theme::TEXT_IVORY),
            ChildOf(button),
        ));
        if action == 0 {
            text.insert(Readout);
        }
    }
}
pub(super) fn update(
    mouse: Res<ButtonInput<MouseButton>>,
    mut prefs: ResMut<SettingsState>,
    controls: Query<(&Control, &RelativeCursorPosition)>,
    mut text: Single<&mut Text, With<Readout>>,
) {
    if !prefs.open {
        return;
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some((control, _)) = controls.iter().find(|(_, c)| c.cursor_over())
    {
        adjust(&mut prefs, control.0);
        crate::game::settings::storage::save(&prefs);
    }
    let copy = label(&prefs);
    if text.0 != copy {
        text.0 = copy;
    }
}
