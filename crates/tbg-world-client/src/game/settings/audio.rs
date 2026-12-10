//! Volume rows and mixer readouts backed by the existing persistent settings.

use bevy::prelude::*;

use super::{SettingsState, copy::Label, panel::Section, view};
use crate::{
    frontier_ui as ui,
    game::{
        hud::selector::Choice,
        i18n::{TextKey, UiFont, tr, ui_text_font},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum VolumeBus {
    Master,
    Ambient,
    Sfx,
    Voice,
    Dialogue,
}

impl VolumeBus {
    fn value(self, settings: &SettingsState) -> f32 {
        match self {
            Self::Master => settings.master_volume,
            Self::Ambient => settings.ambient_volume,
            Self::Sfx => settings.sfx_volume,
            Self::Voice => settings.voice_volume,
            Self::Dialogue => settings.dialogue_volume,
        }
    }

    pub(super) fn step(self, settings: &mut SettingsState, direction: i8) {
        let target = match self {
            Self::Master => &mut settings.master_volume,
            Self::Ambient => &mut settings.ambient_volume,
            Self::Sfx => &mut settings.sfx_volume,
            Self::Voice => &mut settings.voice_volume,
            Self::Dialogue => &mut settings.dialogue_volume,
        };
        *target = ((*target + f32::from(direction) * 0.1) * 100.).round() / 100.;
    }
}

#[derive(Component)]
pub(in crate::game) struct Fill(VolumeBus);

#[derive(Component)]
pub(in crate::game) struct Readout(Choice);

pub(super) fn controls(page: &mut ChildSpawnerCommands, font: &UiFont, settings: &SettingsState) {
    let locale = settings.active_locale();
    for (bus, label) in [
        (VolumeBus::Master, TextKey::SettingsMasterVolume),
        (VolumeBus::Ambient, TextKey::SettingsAmbientVolume),
        (VolumeBus::Sfx, TextKey::SettingsSfxVolume),
        (VolumeBus::Voice, TextKey::SettingsVoiceVolume),
        (VolumeBus::Dialogue, TextKey::SettingsDialogueVolume),
    ] {
        view::setting_row(page, locale, font, Label::Text(label), |row| {
            volume(row, bus, font, settings)
        });
    }
    for (choice, label) in [
        (Choice::Mute, TextKey::SettingsMuted),
        (Choice::Barks, TextKey::SettingsPeriodicBarks),
        (Choice::DialogueCaptions, TextKey::SettingsDialogueCaptions),
    ] {
        view::setting_row(page, locale, font, Label::Text(label), |row| {
            row.spawn(view::button(
                choice,
                Node {
                    min_width: px(112),
                    ..view::button_node()
                },
            ))
            .with_children(|button| {
                button.spawn((
                    Readout(choice),
                    Text::new(readout(choice, settings)),
                    ui_text_font(font, ui::TEXT_SIZE),
                    TextColor(ui::IVORY),
                ));
            });
        });
    }
}

fn volume(row: &mut ChildSpawnerCommands, bus: VolumeBus, font: &UiFont, settings: &SettingsState) {
    row.spawn(Node {
        width: percent(58),
        align_items: AlignItems::Center,
        column_gap: px(8),
        ..default()
    })
    .with_children(|control| {
        step(control, bus, -1, "−", font);
        control
            .spawn((
                Node {
                    height: px(8),
                    min_width: px(24),
                    flex_grow: 1.,
                    border_radius: ui::small_radius(),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(ui::ELEVATED),
            ))
            .with_children(|track| {
                track.spawn((
                    Fill(bus),
                    Node {
                        width: percent(bus.value(settings) * 100.),
                        height: percent(100),
                        border_radius: ui::small_radius(),
                        ..default()
                    },
                    BackgroundColor(ui::GOLD),
                ));
            });
        step(control, bus, 1, "+", font);
        control.spawn((
            Readout(Choice::Level(bus, 0)),
            Text::new(readout(Choice::Level(bus, 0), settings)),
            TextLayout::justify(Justify::Right),
            ui_text_font(font, 13.),
            TextColor(ui::IVORY),
            Node {
                width: px(44),
                ..default()
            },
        ));
    });
}

fn step(parent: &mut ChildSpawnerCommands, bus: VolumeBus, step: i8, symbol: &str, font: &UiFont) {
    parent
        .spawn(view::button(
            Choice::Level(bus, step),
            Node {
                width: px(33),
                padding: UiRect::ZERO,
                flex_shrink: 0.,
                ..view::button_node()
            },
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(symbol),
                ui_text_font(font, 18.),
                TextColor(ui::GOLD_BRIGHT),
            ));
        });
}

fn readout(choice: Choice, settings: &SettingsState) -> String {
    let enabled = match choice {
        Choice::Level(bus, _) => return format!("{:.0}%", bus.value(settings) * 100.),
        Choice::Mute => settings.muted,
        Choice::Barks => settings.periodic_barks,
        Choice::DialogueCaptions => settings.dialogue_captions,
        _ => return String::new(),
    };
    tr(
        settings.active_locale(),
        if enabled {
            TextKey::SettingsOn
        } else {
            TextKey::SettingsOff
        },
    )
    .to_owned()
}

pub(in crate::game) fn update(
    settings: Res<SettingsState>,
    mut fills: Query<(&Fill, &mut Node)>,
    mut labels: Query<(&Readout, &mut Text)>,
) {
    if !settings.open || settings.section != Section::Audio {
        return;
    }
    for (fill, node) in &mut fills {
        node.map_unchanged(|node| &mut node.width)
            .set_if_neq(percent(fill.0.value(&settings) * 100.));
    }
    for (label, mut text) in &mut labels {
        text.set_if_neq(Text::new(readout(label.0, &settings)));
    }
}
