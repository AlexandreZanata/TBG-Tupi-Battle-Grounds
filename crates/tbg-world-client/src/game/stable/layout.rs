//! Build the stable's mount list, offscreen preview and tabbed customization controls.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::super::{i18n, mount_profile::STABLE_MOUNTS, settings::SettingsState};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, CARD_BG, Control, OPTIONS_PER_PAGE, StableCloseButton,
    StableLabel, StableModal, StablePromptButton, StableUiState, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED,
    Tab, preview,
};

pub(in crate::game) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<SettingsState>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.init_resource::<StableUiState>();
    prompt(&mut commands, settings.active_locale());
    let anchor = commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: vh(12.0),
            left: px(0),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .id();
    let modal = commands
        .spawn((
            StableModal,
            crate::game::hud::viewport::HudDock::ModalTop,
            crate::game::map::GameplayHud,
            GlobalZIndex(25),
            RelativeCursorPosition::default(),
            ChildOf(anchor),
            Node {
                width: px(840),
                max_width: vw(94.0),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(16)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(10)),
                display: Display::None,
                ..default()
            },
        ))
        .id();
    crate::game::hud::viewport::metal_frame(
        &mut commands,
        modal,
        &asset_server,
        "ui/field-kit/satchel.png",
    );
    header(&mut commands, modal, settings.active_locale());
    let body = container(
        &mut commands,
        modal,
        Node {
            width: percent(100),
            column_gap: px(10),
            ..default()
        },
    );
    mount_list(&mut commands, body, &asset_server);
    let image = preview::camera(&mut commands, &mut images);
    preview_area(&mut commands, body, image);
    controls(&mut commands, body);
    label(
        &mut commands,
        modal,
        StableLabel::Outcome,
        "",
        12.0,
        TEXT_MUTED,
    );
}

fn prompt(commands: &mut Commands, locale: i18n::Locale) {
    let node = commands
        .spawn((
            StablePromptButton,
            crate::game::hud::viewport::HudDock::BottomCentre,
            crate::game::map::GameplayHud,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                bottom: vh(15.6),
                left: percent(50),
                margin: UiRect::left(px(-175)),
                width: px(350),
                padding: UiRect::axes(px(14), px(8)),
                border: UiRect::all(px(1.8)),
                border_radius: BorderRadius::all(px(8)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.14, 0.10, 0.05, 0.92)),
            BorderColor::all(BORDER_ACTIVE),
        ))
        .id();
    fixed(
        commands,
        node,
        locale,
        i18n::TextKey::StablePrompt,
        13.5,
        TEXT_GOLD,
    );
}

fn header(commands: &mut Commands, modal: Entity, locale: i18n::Locale) {
    let head = container(
        commands,
        modal,
        Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
    );
    fixed(
        commands,
        head,
        locale,
        i18n::TextKey::StableTitle,
        16.0,
        TEXT_GOLD,
    );
    let close = commands
        .spawn((
            StableCloseButton,
            RelativeCursorPosition::default(),
            button_node(),
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(head),
        ))
        .id();
    fixed(
        commands,
        close,
        locale,
        i18n::TextKey::StableCloseButton,
        11.5,
        TEXT_IVORY,
    );
    let tabs = container(
        commands,
        modal,
        Node {
            column_gap: px(6),
            ..default()
        },
    );
    for tab in Tab::ALL {
        button(commands, tabs, Control::Tab(tab));
    }
}

fn mount_list(commands: &mut Commands, parent: Entity, assets: &AssetServer) {
    let list = container(
        commands,
        parent,
        Node {
            width: px(166),
            min_width: px(126),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
    );
    for (index, mount) in STABLE_MOUNTS.iter().enumerate() {
        let card = commands
            .spawn((
                Control::Inspect(mount.catalog_key),
                crate::game::hud::selector::Choice::Mount(index),
                RelativeCursorPosition::default(),
                Node {
                    width: percent(100),
                    min_height: px(36),
                    column_gap: px(5),
                    justify_content: JustifyContent::Start,
                    ..button_node()
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(BORDER_BRASS),
                ChildOf(list),
            ))
            .id();
        commands.spawn((
            ImageNode::new(assets.load(mount.icon_path)),
            Node {
                width: px(28),
                height: px(28),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(card),
        ));
        label(
            commands,
            card,
            StableLabel::MountName(mount.catalog_key),
            "",
            11.0,
            TEXT_IVORY,
        );
    }
}

fn preview_area(commands: &mut Commands, parent: Entity, image: Handle<Image>) {
    let column = container(
        commands,
        parent,
        Node {
            flex_grow: 1.0,
            flex_basis: px(320),
            min_width: px(130),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
    );
    label(commands, column, StableLabel::Heading, "", 15.0, TEXT_GOLD);
    label(
        commands,
        column,
        StableLabel::Experience,
        "",
        12.0,
        TEXT_IVORY,
    );
    commands.spawn((
        preview::PreviewArea,
        RelativeCursorPosition::default(),
        ImageNode::new(image),
        Node {
            width: percent(100),
            min_height: px(168),
            aspect_ratio: Some(preview::ASPECT),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(5)),
            ..default()
        },
        BorderColor::all(BORDER_BRASS),
        ChildOf(column),
    ));
    label(
        commands,
        column,
        StableLabel::PreviewHint,
        "",
        11.0,
        TEXT_MUTED,
    );
    button(commands, column, Control::Compare);
}

fn controls(commands: &mut Commands, parent: Entity) {
    let column = container(
        commands,
        parent,
        Node {
            width: px(238),
            min_width: px(154),
            min_height: px(318),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..default()
        },
    );
    for index in 0..OPTIONS_PER_PAGE {
        button(commands, column, Control::Row(index));
    }
    let pages = container(
        commands,
        column,
        Node {
            column_gap: px(6),
            ..default()
        },
    );
    button(commands, pages, Control::Previous);
    button(commands, pages, Control::Next);
    commands.spawn((
        super::OptionIcon::default(),
        ImageNode::default(),
        Node {
            display: Display::None,
            width: px(30),
            height: px(30),
            ..default()
        },
        ChildOf(column),
    ));
    label(commands, column, StableLabel::Detail, "", 12.0, TEXT_MUTED);

    for control in [
        Control::Apply,
        Control::UseMount,
        Control::Restore,
        Control::Retry,
    ] {
        button(commands, column, control);
    }
}

fn button(commands: &mut Commands, parent: Entity, control: Control) {
    let node = commands
        .spawn((
            control,
            RelativeCursorPosition::default(),
            button_node(),
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(parent),
        ))
        .id();
    label(
        commands,
        node,
        StableLabel::Control(control),
        "",
        12.0,
        TEXT_IVORY,
    );
}

fn button_node() -> Node {
    Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        padding: UiRect::axes(px(7), px(4)),
        border: UiRect::all(px(1.0)),
        border_radius: BorderRadius::all(px(5)),
        ..default()
    }
}

fn container(commands: &mut Commands, parent: Entity, node: Node) -> Entity {
    commands.spawn((node, ChildOf(parent))).id()
}

fn fixed(
    commands: &mut Commands,
    parent: Entity,
    locale: i18n::Locale,
    key: i18n::TextKey,
    points: f32,
    color: Color,
) {
    label(
        commands,
        parent,
        StableLabel::Fixed(key),
        i18n::tr(locale, key),
        points,
        color,
    );
}

fn label(
    commands: &mut Commands,
    parent: Entity,
    marker: StableLabel,
    text: &str,
    points: f32,
    color: Color,
) {
    commands.spawn((
        marker,
        Text::new(text),
        TextFont::from_font_size(points),
        TextColor(color),
        ChildOf(parent),
    ));
}
