//! Field dossier cards and rotating on-foot or saddled character portraits.

use super::{RosterState, entries};
use crate::frontier_ui as theme;
use crate::game::{
    counter_kit::header_node,
    i18n::{Locale, UiFont, ui_text_font},
    map::GameplayHud,
    settings::SettingsState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Action {
    Select(usize),
    Mounted(bool),
    Equip,
    Close,
}
#[derive(Component)]
pub(super) struct Panel;
#[derive(Component)]
pub(super) struct Preview;
#[derive(Component, Clone, Copy)]
pub(super) enum Caption {
    Heading,
    Name,
    Description,
    Card(usize),
    Foot,
    Mount,
    Equip,
    Close,
}

#[derive(Resource)]
pub(super) struct Portraits {
    strips: Vec<[Handle<Image>; 2]>,
    atlas: Handle<TextureAtlasLayout>,
}

fn label(
    parent: &mut ChildSpawnerCommands,
    caption: Caption,
    font: &UiFont,
    size: f32,
    color: Color,
) {
    parent.spawn((
        caption,
        Text::new(""),
        ui_text_font(font, size),
        TextColor(color),
    ));
}

fn button(parent: &mut ChildSpawnerCommands, action: Action, caption: Caption, font: &UiFont) {
    parent
        .spawn((
            action,
            RelativeCursorPosition::default(),
            Node {
                border_radius: theme::small_radius(),
                padding: UiRect::axes(px(13.), px(7.)),
                border: UiRect::all(px(1.)),
                ..default()
            },
            BorderColor::all(theme::BORDER),
            BackgroundColor(theme::CARD),
        ))
        .with_children(|p| label(p, caption, font, 14., theme::IVORY));
}

pub(super) fn setup(
    mut commands: Commands,
    font: Res<UiFont>,
    server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let strips = entries()
        .iter()
        .map(|look| {
            ["foot", "mounted"].map(|pose| server.load(format!("ui/roster/{}_{pose}.png", look.id)))
        })
        .collect();
    let atlas = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(224, 256),
        8,
        1,
        None,
        None,
    ));
    commands.insert_resource(Portraits { strips, atlas });
    commands
        .spawn((
            Panel,
            GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.),
                height: percent(100.),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                display: Display::None,
                ..default()
            },
            GlobalZIndex(89),
            BackgroundColor(theme::SCRIM),
        ))
        .with_children(|p| {
            p.spawn((
                crate::game::hud::viewport::HudDock::ModalCentre,
                Node {
                    width: px(820.),
                    max_width: percent(94.),
                    padding: UiRect::all(px(20.)),
                    border: UiRect::all(px(1.)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12.),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(theme::SURFACE),
                BorderColor::all(theme::BRONZE),
            ))
            .with_children(|p| {
                p.spawn((header_node(), BorderColor::all(theme::BORDER)))
                    .with_children(|p| {
                        p.spawn((
                            Caption::Heading,
                            Text::new(""),
                            TextFont::from_font_size(theme::TITLE_SIZE)
                                .with_font(theme::title_font(&server)),
                            TextColor(theme::IVORY),
                        ));
                        button(p, Action::Close, Caption::Close, &font);
                    });
                p.spawn(Node {
                    column_gap: px(16.),
                    ..default()
                })
                .with_children(|p| {
                    p.spawn(Node {
                        width: px(168.),
                        row_gap: px(8.),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    })
                    .with_children(|p| {
                        for (i, look) in entries().iter().enumerate() {
                            p.spawn((
                                Action::Select(i),
                                RelativeCursorPosition::default(),
                                Node {
                                    height: px(57.),
                                    align_items: AlignItems::Center,
                                    padding: UiRect::all(px(4.)),
                                    border: UiRect::all(px(1.)),
                                    column_gap: px(7.),
                                    border_radius: theme::small_radius(),
                                    ..default()
                                },
                                BorderColor::all(theme::BORDER),
                                BackgroundColor(theme::CARD),
                            ))
                            .with_children(|p| {
                                p.spawn((
                                    ImageNode::new(
                                        server.load(format!("ui/roster/{}_portrait.png", look.id)),
                                    ),
                                    Node {
                                        width: px(46.),
                                        height: px(46.),
                                        ..default()
                                    },
                                ));
                                label(p, Caption::Card(i), &font, 14., theme::IVORY);
                            });
                        }
                    });
                    p.spawn((
                        Preview,
                        ImageNode::default(),
                        Node {
                            width: px(224.),
                            height: px(256.),
                            ..default()
                        },
                    ));
                    p.spawn(Node {
                        flex_grow: 1.,
                        flex_basis: px(0.),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(12.),
                        ..default()
                    })
                    .with_children(|p| {
                        p.spawn((
                            Caption::Name,
                            Text::new(""),
                            TextFont::from_font_size(24.).with_font(theme::title_font(&server)),
                            TextColor(theme::IVORY),
                        ));
                        label(p, Caption::Description, &font, 15., theme::SECONDARY);
                        p.spawn(Node {
                            column_gap: px(4.),
                            flex_wrap: FlexWrap::Wrap,
                            ..default()
                        })
                        .with_children(|p| {
                            button(p, Action::Mounted(false), Caption::Foot, &font);
                            button(p, Action::Mounted(true), Caption::Mount, &font);
                        });
                        button(p, Action::Equip, Caption::Equip, &font);
                    });
                });
            });
        });
}

pub(super) fn update(
    state: Res<RosterState>,
    settings: Res<SettingsState>,
    portraits: Res<Portraits>,
    time: Res<Time>,
    mut panel: Single<&mut Node, With<Panel>>,
    mut image: Single<&mut ImageNode, With<Preview>>,
    mut captions: Query<(&Caption, &mut Text)>,
    mut buttons: Query<(
        &Action,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let display = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    if panel.display != display {
        panel.display = display;
    }
    if !state.open {
        return;
    }
    let look = &entries()[state.choice];
    let locale = settings.active_locale();
    let pt = locale == Locale::PtBr;
    let text = |pt_text, en| if pt { pt_text } else { en };
    for (caption, mut label) in &mut captions {
        let value = match *caption {
            Caption::Heading => text("Personagens", "Characters"),
            Caption::Name => look.name(locale),
            Caption::Description => look.description(locale),
            Caption::Card(i) => entries()[i].name(locale),
            Caption::Foot => text("A pé", "On foot"),
            Caption::Mount => text("Na sela", "Mounted"),
            Caption::Equip => text("Escolher [Enter]", "Choose [Enter]"),
            Caption::Close => text("Fechar [Esc]", "Close [Esc]"),
        };
        if label.0 != value {
            label.0 = value.to_owned();
        }
    }
    image.image = portraits.strips[state.choice][usize::from(state.mounted)].clone();
    image.texture_atlas = Some(TextureAtlas {
        layout: portraits.atlas.clone(),
        index: (time.elapsed_secs() * 2.0) as usize % 8,
    });
    for (action, cursor, mut bg, mut border) in &mut buttons {
        let selected =
            *action == Action::Select(state.choice) || *action == Action::Mounted(state.mounted);
        bg.set_if_neq(BackgroundColor(if selected || *action == Action::Equip {
            theme::SELECTED
        } else if cursor.cursor_over() {
            theme::ELEVATED
        } else {
            theme::CARD
        }));
        border.set_if_neq(BorderColor::all(if selected || *action == Action::Equip {
            theme::GOLD
        } else {
            theme::BORDER
        }));
    }
}
