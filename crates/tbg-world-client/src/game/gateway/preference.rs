//! Persistent player control over the environmental passage effects, independent of vegetation and audio.

use crate::game::{
    hud::{selector::Choice, theme},
    i18n::{Locale, UiFont, ui_text_font},
    settings::SettingsState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component)]
pub(super) struct EnergyControl;
#[derive(Component)]
pub(super) struct EnergyLabel;

fn caption(settings: &SettingsState) -> &'static str {
    match (settings.active_locale(), settings.passage_energy) {
        (Locale::PtBr, true) => "Energia das passagens  ·  Ligada",
        (Locale::PtBr, false) => "Energia das passagens  ·  Desligada",
        (Locale::EnUs, true) => "Passage energy  ·  On",
        (Locale::EnUs, false) => "Passage energy  ·  Off",
    }
}

pub(in crate::game) fn button(
    commands: &mut Commands,
    parent: Entity,
    font: &UiFont,
    settings: &SettingsState,
) {
    let id = commands
        .spawn((
            EnergyControl,
            Choice::PassageEnergy,
            RelativeCursorPosition::default(),
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(8), px(5)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(theme::CARD_BG),
            BorderColor::all(theme::PANEL_BORDER),
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        EnergyLabel,
        Text::new(caption(settings)),
        ui_text_font(font, 11.5),
        TextColor(theme::TEXT_IVORY),
        ChildOf(id),
    ));
}

pub(super) fn update(
    mouse: Res<ButtonInput<MouseButton>>,
    mut settings: ResMut<SettingsState>,
    control: Single<&RelativeCursorPosition, With<EnergyControl>>,
    mut label: Single<&mut Text, With<EnergyLabel>>,
) {
    if !settings.open {
        return;
    }
    if mouse.just_pressed(MouseButton::Left) && control.cursor_over() {
        settings.passage_energy = !settings.passage_energy;
        crate::game::settings::storage::save(&settings);
    }
    let desired = caption(&settings);
    if label.0 != desired {
        label.0 = desired.into();
    }
}
