//! UI node tree construction for the owned-mount cards at Casa da Montaria.

use crate::frontier_ui as theme;
use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::super::{i18n, mount_profile::STABLE_MOUNTS, settings::SettingsState};
use super::{
    BORDER_BRASS, CARD_BG, StableCloseButton, StableLabel, StableModal, StableMountButton,
    StableUiState, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED,
};

pub(super) fn family_index(catalog_key: &str) -> u8 {
    if catalog_key == "starter-mount" {
        0
    } else if catalog_key.starts_with("carnotaurus") {
        1
    } else if catalog_key.starts_with("parasaurolophus") {
        3
    } else if catalog_key.starts_with("triceratops") {
        4
    } else {
        2
    }
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<SettingsState>,
    font: Res<i18n::UiFont>,
) {
    commands.init_resource::<StableUiState>();
    let locale = settings.active_locale();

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
                top: px(124),
                left: percent(50),
                margin: UiRect::left(px(-378)),
                width: px(756),
                max_height: vh(78.),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                padding: UiRect::all(px(18)),
                border: UiRect::all(px(1.)),
                border_radius: theme::radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BRONZE),
        ))
        .id();

    let header = commands
        .spawn((
            crate::game::counter_kit::header_node(),
            BorderColor::all(theme::BORDER),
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
        TextFont::from_font_size(theme::TITLE_SIZE).with_font(theme::title_font(&asset_server)),
        TextColor(TEXT_IVORY),
        ChildOf(title_col),
    ));
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StableSubtitle),
        Text::new(i18n::tr(locale, i18n::TextKey::StableSubtitle)),
        i18n::ui_text_font(&font, 13.),
        TextColor(TEXT_MUTED),
        ChildOf(title_col),
    ));

    let close_btn = commands
        .spawn((
            StableCloseButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(12), px(6)),
                border: UiRect::all(px(1.2)),
                border_radius: theme::small_radius(),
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
        i18n::ui_text_font(&font, 13.),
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
                    border: UiRect::all(px(1.)),
                    border_radius: theme::small_radius(),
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
            TextFont::from_font_size(16.).with_font(theme::title_font(&asset_server)),
            TextColor(TEXT_IVORY),
            ChildOf(card),
        ));
        commands.spawn((
            Text::new(mount.hp_label),
            i18n::ui_text_font(&font, 12.),
            TextColor(TEXT_IVORY),
            ChildOf(card),
        ));
        let fam = family_index(mount.catalog_key);
        commands.spawn((
            StableLabel::MountRole(fam),
            Text::new(i18n::stable_role(locale, fam)),
            i18n::ui_text_font(&font, 12.),
            TextColor(TEXT_MUTED),
            ChildOf(card),
        ));
        commands.spawn((
            StableLabel::MountExperience(mount.catalog_key),
            Text::new("XP 0"),
            i18n::ui_text_font(&font, 12.),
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
            i18n::ui_text_font(&font, 12.),
            TextColor(TEXT_GOLD),
            ChildOf(card),
        ));
    }
}
