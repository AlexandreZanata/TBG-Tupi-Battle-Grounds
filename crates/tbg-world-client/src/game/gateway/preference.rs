//! Persistent player control over the environmental passage effects, independent of vegetation and audio.

use crate::frontier_ui as ui;
use crate::game::{
    hud::selector::Choice,
    i18n::{TextKey, UiFont, tr, ui_text_font},
    settings::{
        SettingsState,
        panel::{PointerChoice, Section},
    },
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component)]
pub(super) struct EnergyLabel;

fn caption(settings: &SettingsState) -> &'static str {
    tr(
        settings.active_locale(),
        if settings.passage_energy {
            TextKey::SettingsOn
        } else {
            TextKey::SettingsOff
        },
    )
}

pub(in crate::game) fn button(
    commands: &mut Commands,
    parent: Entity,
    font: &UiFont,
    settings: &SettingsState,
) {
    let id = commands
        .spawn((
            PointerChoice,
            Choice::PassageEnergy,
            RelativeCursorPosition::default(),
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                min_width: px(112),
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
        .id();
    commands.spawn((
        EnergyLabel,
        Text::new(caption(settings)),
        ui_text_font(font, ui::TEXT_SIZE),
        TextColor(ui::IVORY),
        ChildOf(id),
    ));
}

pub(super) fn update(
    settings: Res<SettingsState>,
    mut label: Single<&mut Text, With<EnergyLabel>>,
) {
    if settings.open && settings.section == Section::Graphics {
        let desired = caption(&settings);
        if label.0 != desired {
            label.0 = desired.to_owned();
        }
    }
}
