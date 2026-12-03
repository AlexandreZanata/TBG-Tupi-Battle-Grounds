//! UI node tree construction for the Casa da Montaria prompt and owned-mount cards.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::super::{i18n, mount_profile::STABLE_MOUNTS, settings::SettingsState};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, CARD_BG, StableCloseButton, StableLabel, StableModal,
    StableMountButton, StablePromptButton, StableUiState, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED,
};

pub(super) fn family_index(catalog_key: &str) -> u8 {
    if catalog_key == "starter-mount" {
        0
    } else if catalog_key.starts_with("carnotaurus") {
        1
    } else {
        2
    }
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<SettingsState>,
) {
    commands.init_resource::<StableUiState>();
    let locale = settings.active_locale();

    // 1. Proximity prompt above the bottom bars (visible only inside the Casa da Montaria yard).
    let prompt = commands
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
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StablePrompt),
        Text::new(i18n::tr(locale, i18n::TextKey::StablePrompt)),
        TextFont::from_font_size(13.5),
        TextColor(TEXT_GOLD),
        ChildOf(prompt),
    ));

    // Only cards included in the private ownership view become visible.
    let modal = commands
        .spawn((
            StableModal,
            crate::game::hud::viewport::HudDock::ModalTop,
            crate::game::map::GameplayHud,
            GlobalZIndex(25),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(140),
                left: percent(50),
                margin: UiRect::left(px(-310)),
                width: px(620),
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

    let header = commands
        .spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(modal),
        ))
        .id();

    let title_col = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                ..default()
            },
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StableTitle),
        Text::new(i18n::tr(locale, i18n::TextKey::StableTitle)),
        TextFont::from_font_size(16.0),
        TextColor(TEXT_GOLD),
        ChildOf(title_col),
    ));
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StableSubtitle),
        Text::new(i18n::tr(locale, i18n::TextKey::StableSubtitle)),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_MUTED),
        ChildOf(title_col),
    ));

    let close_btn = commands
        .spawn((
            StableCloseButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(10), px(4)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StableCloseButton),
        Text::new(i18n::tr(locale, i18n::TextKey::StableCloseButton)),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_IVORY),
        ChildOf(close_btn),
    ));

    // One visible card per owned species.
    let grid = commands
        .spawn((
            Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(8),
                row_gap: px(8),
                justify_content: JustifyContent::Center,
                ..default()
            },
            ChildOf(modal),
        ))
        .id();

    for (index, mount) in STABLE_MOUNTS.iter().enumerate() {
        let icon: Handle<Image> = asset_server.load(mount.icon_path);
        let card = commands
            .spawn((
                StableMountButton(mount.catalog_key),
                crate::game::hud::selector::Choice::Mount(index),
                RelativeCursorPosition::default(),
                Node {
                    display: Display::None,
                    width: px(164),
                    height: px(194),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    padding: UiRect::all(px(8)),
                    border: UiRect::all(px(1.8)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(BORDER_BRASS),
                ChildOf(grid),
            ))
            .id();

        commands.spawn((
            ImageNode::new(icon),
            Node {
                width: px(84),
                height: px(84),
                ..default()
            },
            ChildOf(card),
        ));
        commands.spawn((
            StableLabel::MountName(mount.catalog_key),
            Text::new(if mount.catalog_key == "starter-mount" {
                match locale {
                    i18n::Locale::PtBr => "Raptor da Floresta".to_owned(),
                    i18n::Locale::EnUs => "Forest Raptor".to_owned(),
                }
            } else {
                i18n::display_name(locale, mount.catalog_key)
            }),
            TextFont::from_font_size(11.5),
            TextColor(TEXT_IVORY),
            ChildOf(card),
        ));
        commands.spawn((
            Text::new(mount.hp_label),
            TextFont::from_font_size(11.),
            TextColor(TEXT_IVORY),
            ChildOf(card),
        ));
        let fam = family_index(mount.catalog_key);
        commands.spawn((
            StableLabel::MountRole(fam),
            Text::new(i18n::stable_role(locale, fam)),
            TextFont::from_font_size(11.),
            TextColor(TEXT_MUTED),
            ChildOf(card),
        ));
        commands.spawn((
            StableLabel::MountExperience(mount.catalog_key),
            Text::new("XP 0"),
            TextFont::from_font_size(11.),
            TextColor(TEXT_IVORY),
            TextLayout::default().with_no_wrap(),
            ChildOf(card),
        ));
        commands.spawn((
            StableLabel::MountSpeed(mount.speed_label),
            Text::new(
                mount
                    .speed_label
                    .replace("Vel.", i18n::tr(locale, i18n::TextKey::StableSpeedPrefix)),
            ),
            TextFont::from_font_size(11.),
            TextColor(TEXT_GOLD),
            ChildOf(card),
        ));
    }
}
