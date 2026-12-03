//! Field dossier cards and rotating on-foot or saddled character portraits.

use super::{RosterState, entries};
use crate::game::{
    hud::theme,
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
                padding: UiRect::axes(px(13.), px(7.)),
                border: UiRect::all(px(1.)),
                ..default()
            },
            BorderColor::all(theme::PANEL_BORDER),
            BackgroundColor(theme::CARD_BG),
        ))
        .with_children(|p| label(p, caption, font, 14., theme::TEXT_IVORY));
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
            BackgroundColor(Color::srgba(0.025, 0.035, 0.028, 0.66)),
        ))
        .with_children(|p| {
            p.spawn((
                crate::game::hud::viewport::HudDock::ModalCentre,
                Node {
                    width: px(746.),
                    max_width: percent(94.),
                    padding: UiRect::all(px(20.)),
                    border: UiRect::all(px(1.)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12.),
                    ..default()
                },
            ))
            .with_children(|p| {
                // The same stamped frame as the field HUD, behind the dossier content.
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        top: px(0),
                        bottom: px(0),
                        ..default()
                    },
                    ZIndex(-1),
                    crate::game::hud::viewport::sliced_skin(&server, "ui/field-kit/satchel.png"),
                ));
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|p| {
                    label(p, Caption::Heading, &font, 23., theme::TEXT_GOLD);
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
                                    ..default()
                                },
                                BorderColor::all(theme::PANEL_BORDER),
                                BackgroundColor(theme::CARD_BG),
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
                                label(p, Caption::Card(i), &font, 14., theme::TEXT_IVORY);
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
                        label(p, Caption::Name, &font, 23., theme::TEXT_IVORY);
                        label(p, Caption::Description, &font, 15., theme::TEXT_MUTED);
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
    mut buttons: Query<(&Action, &RelativeCursorPosition, &mut BackgroundColor)>,
) {
    panel.display = if state.open {
        Display::Flex
    } else {
        Display::None
    };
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
    for (action, cursor, mut bg) in &mut buttons {
        let selected =
            *action == Action::Select(state.choice) || *action == Action::Mounted(state.mounted);
        bg.0 = if selected {
            Color::srgb(0.30, 0.34, 0.23)
        } else if cursor.cursor_over() {
            Color::srgb(0.27, 0.26, 0.19)
        } else {
            theme::CARD_BG
        };
    }
}
