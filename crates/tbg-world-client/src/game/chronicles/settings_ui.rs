//! The Chronicles rows of the Settings › Controls page (`ADR-0067` §7): rebind the journal and
//! trail keys among the free keys, pick the trail style and length, the map overlay and the HUD
//! tracker. Rows live in the settings modal, which is only in the tree while open (F8).

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::prefs::{ChroniclePrefs, TrailMode};
use crate::{
    frontier_ui as ui,
    game::{
        hud::selector::Choice,
        hunter_bag::tr,
        i18n::{Locale, UiFont, ui_text_font},
        settings::{
            SettingsState,
            panel::{PointerChoice, Section},
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum ChronicleChoice {
    JournalKey = 0,
    TrailKey = 1,
    Trail = 2,
    TrailLength = 3,
    TrailMap = 4,
    Tracker = 5,
}

impl ChronicleChoice {
    const ALL: [Self; 6] = [
        Self::JournalKey,
        Self::TrailKey,
        Self::Trail,
        Self::TrailLength,
        Self::TrailMap,
        Self::Tracker,
    ];

    pub(in crate::game) fn apply(self, prefs: &mut ChroniclePrefs) {
        match self {
            Self::JournalKey => prefs.journal_key = prefs.journal_key.next(prefs.trail_key),
            Self::TrailKey => prefs.trail_key = prefs.trail_key.next(prefs.journal_key),
            Self::Trail => {
                prefs.trail = prefs.trail.next();
                if prefs.trail != TrailMode::Off {
                    prefs.trail_restore = prefs.trail;
                }
            }
            Self::TrailLength => prefs.next_length(),
            Self::TrailMap => prefs.trail_on_map = !prefs.trail_on_map,
            Self::Tracker => prefs.tracker = !prefs.tracker,
        }
    }

    pub(in crate::game) fn selected(self, prefs: &ChroniclePrefs) -> bool {
        match self {
            Self::TrailMap => prefs.trail_on_map,
            Self::Tracker => prefs.tracker,
            _ => false,
        }
    }

    fn label(self, l: Locale) -> &'static str {
        match self {
            Self::JournalKey => tr(l, "Tecla das Crônicas", "Chronicles key"),
            Self::TrailKey => tr(l, "Tecla do Rastro Ancestral", "Ancestral Trail key"),
            Self::Trail => tr(l, "Rastro Ancestral", "Ancestral Trail"),
            Self::TrailLength => tr(l, "Comprimento do rastro", "Trail length"),
            Self::TrailMap => tr(l, "Rastro no mapa", "Trail on the map"),
            Self::Tracker => tr(l, "Rastreador de missão no HUD", "Quest tracker on the HUD"),
        }
    }

    fn caption(self, l: Locale, prefs: &ChroniclePrefs) -> String {
        let on_off = |on: bool| {
            tr(
                l,
                if on { "Ligado" } else { "Desligado" },
                if on { "On" } else { "Off" },
            )
        };
        match self {
            Self::JournalKey => format!("[{}]", prefs.journal_key.label()),
            Self::TrailKey => format!("[{}]", prefs.trail_key.label()),
            Self::Trail => match prefs.trail {
                TrailMode::Off => tr(l, "Desligado", "Off"),
                TrailMode::Subtle => tr(l, "Sutil", "Subtle"),
                TrailMode::Bright => tr(l, "Brilhante", "Bright"),
            }
            .to_owned(),
            Self::TrailLength => format!("{} m", prefs.trail_length_m),
            Self::TrailMap => on_off(prefs.trail_on_map).to_owned(),
            Self::Tracker => on_off(prefs.tracker).to_owned(),
        }
    }
}

#[derive(Component)]
pub(in crate::game) struct Caption(ChronicleChoice);

#[derive(Component)]
pub(in crate::game) struct RowLabel(ChronicleChoice);

#[derive(Component)]
pub(in crate::game) struct Heading;

fn heading(l: Locale) -> &'static str {
    tr(l, "Crônicas da Fronteira", "Chronicles of the Frontier")
}

/// Spawn the Chronicles rows under the Controls page.
pub(in crate::game) fn rows(
    commands: &mut Commands,
    page: Entity,
    font: &UiFont,
    settings: &SettingsState,
) {
    let l = settings.active_locale();
    commands.spawn((
        Heading,
        Text::new(heading(l)),
        ui_text_font(font, 18.),
        TextColor(ui::GOLD_BRIGHT),
        Node {
            margin: UiRect::top(px(10)),
            ..default()
        },
        ChildOf(page),
    ));
    for choice in ChronicleChoice::ALL {
        let row = commands
            .spawn((
                Node {
                    padding: UiRect::top(px(8)),
                    border: UiRect::top(px(1)),
                    min_height: px(44),
                    flex_shrink: 0.,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: px(10),
                    ..default()
                },
                BorderColor::all(ui::BORDER),
                ChildOf(page),
            ))
            .id();
        commands.spawn((
            RowLabel(choice),
            Text::new(choice.label(l)),
            ui_text_font(font, ui::TEXT_SIZE),
            TextColor(ui::IVORY),
            ChildOf(row),
        ));
        let button = commands
            .spawn((
                PointerChoice,
                Choice::Chronicle(choice),
                RelativeCursorPosition::default(),
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    min_width: px(132),
                    min_height: px(36),
                    padding: UiRect::axes(px(12), px(6)),
                    border: UiRect::all(px(1)),
                    border_radius: ui::small_radius(),
                    ..default()
                },
                BackgroundColor(ui::CARD),
                BorderColor::all(ui::BORDER),
                ChildOf(row),
            ))
            .id();
        commands.spawn((
            Caption(choice),
            Text::new(choice.caption(l, &settings.chronicles)),
            ui_text_font(font, ui::TEXT_SIZE),
            TextColor(ui::IVORY),
            ChildOf(button),
        ));
    }
}

/// Keep captions and labels true to the preferences and language while the page is shown.
#[allow(clippy::type_complexity)]
pub(super) fn update(
    settings: Res<SettingsState>,
    mut captions: Query<(&Caption, &mut Text), (Without<RowLabel>, Without<Heading>)>,
    mut labels: Query<(&RowLabel, &mut Text), (Without<Caption>, Without<Heading>)>,
    mut headings: Query<&mut Text, (With<Heading>, Without<Caption>, Without<RowLabel>)>,
) {
    if !settings.open || settings.section != Section::Controls || !settings.is_changed() {
        return;
    }
    let l = settings.active_locale();
    for (caption, mut text) in &mut captions {
        let want = caption.0.caption(l, &settings.chronicles);
        if text.0 != want {
            text.0 = want;
        }
    }
    for (label, mut text) in &mut labels {
        let want = label.0.label(l);
        if text.0 != want {
            text.0 = want.to_owned();
        }
    }
    for mut text in &mut headings {
        if text.0 != heading(l) {
            text.0 = heading(l).to_owned();
        }
    }
}
