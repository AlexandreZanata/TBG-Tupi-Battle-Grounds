//! Native settings shell, sidebar, and layout for existing settings controls.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::{
    SettingsState, audio,
    copy::{self, Label},
    lifecycle::Art,
    panel::{Modal, Page, PointerChoice, ScrollArea, Section, SelectedMark, visible},
    quality,
};
use crate::{
    frontier_ui as ui,
    game::{
        hud::selector::Choice,
        i18n::{LanguagePreference, Locale, TextKey, UiFont, ui_text_font},
        map::GameplayHud,
    },
};

struct Fonts<'a> {
    body: &'a UiFont,
    title: Handle<Font>,
}

impl Fonts<'_> {
    fn heading(&self, size: f32) -> TextFont {
        TextFont::from_font_size(size).with_font(self.title.clone())
    }
}

/// The open modal, built from the settings as they stand: it is in the tree only while open.
pub(super) fn spawn(commands: &mut Commands, font: &UiFont, art: &Art, settings: &SettingsState) {
    let fonts = Fonts {
        body: font,
        title: art.title.clone(),
    };
    commands
        .spawn((
            Modal,
            GameplayHud,
            // Keep settings above field services and below the atlas and roster.
            GlobalZIndex(50),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(ui::SCRIM),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: percent(60),
                        max_width: px(960),
                        height: percent(72),
                        max_height: px(620),
                        border: UiRect::all(px(1)),
                        border_radius: ui::radius(),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(ui::SURFACE),
                    BorderColor::all(ui::BRONZE),
                ))
                .with_children(|card| {
                    let locale = settings.active_locale();
                    header(card, art, &fonts, locale);
                    body(card, &fonts, settings);
                    footer(card, &fonts, locale);
                });
        });
}

fn header(parent: &mut ChildSpawnerCommands, art: &Art, fonts: &Fonts, locale: Locale) {
    parent
        .spawn((
            Node {
                min_height: px(68),
                border_radius: BorderRadius::top(px(ui::RADIUS)),
                padding: UiRect::axes(px(22), px(10)),
                border: UiRect::bottom(px(1)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(12),
                flex_shrink: 0.,
                ..default()
            },
            BorderColor::all(ui::BRONZE),
            BackgroundColor(ui::DEEP),
        ))
        .with_children(|header| {
            header.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    top: px(0),
                    bottom: px(0),
                    width: percent(50),
                    border_radius: BorderRadius {
                        top_right: px(ui::RADIUS).into(),
                        ..default()
                    },
                    ..default()
                },
                ImageNode::new(art.banner.clone())
                    .with_rect(Rect::new(560., 180., 1280., 324.))
                    .with_color(Color::srgba(0.58, 0.53, 0.36, 0.55)),
            ));
            header
                .spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(12),
                    ..default()
                })
                .with_children(|title| {
                    title.spawn((
                        Node {
                            width: px(29),
                            height: px(29),
                            ..default()
                        },
                        ImageNode::new(art.icon.clone()),
                    ));
                    copy::text(
                        title,
                        locale,
                        Label::Text(TextKey::SettingsTitle),
                        fonts.heading(ui::TITLE_SIZE),
                        ui::IVORY,
                    );
                });
            header
                .spawn(button(
                    Choice::SettingsClose,
                    Node {
                        min_height: px(38),
                        column_gap: px(8),
                        ..button_node()
                    },
                ))
                .with_children(|close| {
                    close.spawn((
                        Text::new("×"),
                        ui_text_font(fonts.body, 21.),
                        TextColor(ui::GOLD_BRIGHT),
                    ));
                    copy::ui_label(
                        close,
                        locale,
                        Label::Text(TextKey::SettingsClose),
                        fonts.body,
                        14.,
                        ui::IVORY,
                    );
                });
        });
}

fn body(parent: &mut ChildSpawnerCommands, fonts: &Fonts, settings: &SettingsState) {
    let locale = settings.active_locale();
    parent
        .spawn(Node {
            flex_grow: 1.,
            min_height: px(0),
            ..default()
        })
        .with_children(|body| {
            sidebar(body, fonts, settings);
            body.spawn((
                ScrollArea,
                RelativeCursorPosition::default(),
                ScrollPosition::default(),
                Node {
                    flex_grow: 1.,
                    min_width: px(0),
                    min_height: px(0),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow {
                        x: OverflowAxis::Clip,
                        y: OverflowAxis::Scroll,
                    },
                    ..default()
                },
            ))
            .with_children(|area| {
                for section in Section::ALL {
                    area.spawn((
                        Page(section),
                        Node {
                            display: visible(section == settings.section),
                            width: percent(100),
                            flex_direction: FlexDirection::Column,
                            flex_shrink: 0.,
                            padding: UiRect::axes(px(22), px(17)),
                            row_gap: px(13),
                            ..default()
                        },
                    ))
                    .with_children(|page| {
                        copy::text(
                            page,
                            locale,
                            Label::Heading(section),
                            fonts.heading(25.),
                            ui::IVORY,
                        );
                        match section {
                            Section::General => general(page, fonts.body, settings),
                            Section::Audio => audio::controls(page, fonts.body, settings),
                            Section::Graphics => graphics(page, fonts, settings),
                            Section::Controls => controls(page, fonts.body, settings),
                        }
                    });
                }
            });
        });
}

fn sidebar(parent: &mut ChildSpawnerCommands, fonts: &Fonts, settings: &SettingsState) {
    parent
        .spawn((
            Node {
                width: percent(23),
                max_width: px(205),
                flex_shrink: 0.,
                flex_direction: FlexDirection::Column,
                border: UiRect::right(px(1)),
                padding: UiRect::axes(px(12), px(17)),
                row_gap: px(8),
                ..default()
            },
            BackgroundColor(ui::DEEP),
            BorderColor::all(ui::BORDER),
        ))
        .with_children(|sidebar| {
            let locale = settings.active_locale();
            for section in Section::ALL {
                let choice = Choice::SettingsTab(section);
                sidebar
                    .spawn(button(
                        choice,
                        Node {
                            width: percent(100),
                            min_height: px(43),
                            justify_content: JustifyContent::SpaceBetween,
                            ..button_node()
                        },
                    ))
                    .with_children(|tab| {
                        copy::ui_label(
                            tab,
                            locale,
                            Label::Section(section),
                            fonts.body,
                            16.,
                            ui::IVORY,
                        );
                        mark(tab, choice, section == settings.section, "›", fonts.body);
                    });
            }
        });
}

fn general(page: &mut ChildSpawnerCommands, font: &UiFont, settings: &SettingsState) {
    let locale = settings.active_locale();
    page.spawn(Node {
        column_gap: px(8),
        row_gap: px(6),
        flex_wrap: FlexWrap::Wrap,
        ..default()
    })
    .with_children(|row| {
        for (index, (pref, key)) in [
            (LanguagePreference::Auto, TextKey::SettingsLangAuto),
            (LanguagePreference::PtBr, TextKey::SettingsLangPt),
            (LanguagePreference::EnUs, TextKey::SettingsLangEn),
        ]
        .into_iter()
        .enumerate()
        {
            let choice = Choice::Language(index);
            row.spawn(button(
                choice,
                Node {
                    column_gap: px(8),
                    ..button_node()
                },
            ))
            .with_children(|control| {
                copy::ui_label(
                    control,
                    locale,
                    Label::Text(key),
                    font,
                    ui::TEXT_SIZE,
                    ui::IVORY,
                );
                mark(control, choice, settings.language == pref, "●", font);
            });
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let page_id = page.target_entity();
        crate::desktop_update::widget(&mut page.commands(), page_id, font, true);
    }
}

fn graphics(page: &mut ChildSpawnerCommands, fonts: &Fonts, settings: &SettingsState) {
    let locale = settings.active_locale();
    copy::ui_label(
        page,
        locale,
        Label::GraphicsSummary,
        fonts.body,
        ui::TEXT_SIZE,
        ui::SECONDARY,
    );
    quality::cards(page, fonts.body, &fonts.title, settings);
    setting_row(page, locale, fonts.body, Label::Passage, |row| {
        let id = row.target_entity();
        crate::game::gateway::preference::button(&mut row.commands(), id, fonts.body, settings);
    });
}

fn controls(page: &mut ChildSpawnerCommands, font: &UiFont, settings: &SettingsState) {
    setting_row(page, settings.active_locale(), font, Label::Camera, |row| {
        let id = row.target_entity();
        crate::game::camera_mode::button(&mut row.commands(), id, font, settings);
    });
    let id = page.target_entity();
    crate::game::camera_mode::tuning::row(&mut page.commands(), id, font, settings);
    crate::game::chronicles::settings_rows(&mut page.commands(), id, font, settings);
}

fn footer(parent: &mut ChildSpawnerCommands, fonts: &Fonts, locale: Locale) {
    parent
        .spawn((
            Node {
                border_radius: BorderRadius::bottom(px(ui::RADIUS)),
                min_height: px(44),
                border: UiRect::top(px(1)),
                padding: UiRect::axes(px(22), px(7)),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            },
            BackgroundColor(ui::DEEP),
            BorderColor::all(ui::BORDER),
        ))
        .with_children(|footer| {
            footer.spawn((
                Text::new("●"),
                ui_text_font(fonts.body, 16.),
                TextColor(ui::SUCCESS),
            ));
            copy::ui_label(
                footer,
                locale,
                Label::Text(TextKey::SettingsSavedHint),
                fonts.body,
                13.,
                ui::SECONDARY,
            );
        });
}

pub(super) fn setting_row(
    parent: &mut ChildSpawnerCommands,
    locale: Locale,
    font: &UiFont,
    label: Label,
    contents: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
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
        ))
        .with_children(|row| {
            copy::ui_label(row, locale, label, font, ui::TEXT_SIZE, ui::IVORY);
            contents(row);
        });
}

pub(super) fn button(choice: Choice, node: Node) -> impl Bundle {
    (
        PointerChoice,
        choice,
        RelativeCursorPosition::default(),
        node,
        BackgroundColor(ui::CARD),
        BorderColor::all(ui::BORDER),
    )
}

pub(super) fn button_node() -> Node {
    Node {
        padding: UiRect::axes(px(12), px(6)),
        min_height: px(36),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        border: UiRect::all(px(1)),
        border_radius: ui::small_radius(),
        ..default()
    }
}

pub(super) fn mark(
    parent: &mut ChildSpawnerCommands,
    choice: Choice,
    active: bool,
    value: &str,
    font: &UiFont,
) {
    parent
        .spawn(Node {
            width: px(16),
            flex_shrink: 0.,
            ..default()
        })
        .with_children(|slot| {
            slot.spawn((
                SelectedMark(choice),
                Node {
                    display: visible(active),
                    ..default()
                },
                Text::new(value),
                ui_text_font(font, 16.),
                TextColor(ui::GOLD_BRIGHT),
            ));
        });
}
