//! UI node builders for the top-left frontier crest and collapsible `[H]` controls drawer.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::crest::{
    AlertBanner, CompassLabel, ControlsDrawer, ControlsHelpText, CooldownFill, HelpToggleButton,
    HpFill, HpText, RegionLabel, TokensLabel, WeaponIcon, WeaponNameLabel,
};
use super::theme::{HP_BG, HP_FILL, PANEL_BORDER, READY_FILL, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED};
use crate::game::{i18n, settings::panel::SettingsToggleButton};

pub(super) fn spawn_crest(
    commands: &mut Commands,
    initial_icon: Handle<Image>,
    locale: i18n::Locale,
    assets: &AssetServer,
) {
    let root = commands
        .spawn((
            crate::game::hud::viewport::HudDock::TopLeft,
            RelativeCursorPosition::default(),
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                left: vw(1.65),
                top: vh(2.4),
                width: px(334),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::axes(px(14), px(10)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
        ))
        .id();
    crate::game::hud::viewport::metal_frame(commands, root, assets, "ui/field-kit/crest.png");

    let top_row = commands
        .spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            },
            ChildOf(root),
        ))
        .id();

    commands.spawn((
        RegionLabel,
        Text::new("Connecting..."),
        TextFont::from_font_size(16.0),
        TextColor(TEXT_IVORY),
        ChildOf(top_row),
    ));

    let right_pills = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            },
            ChildOf(top_row),
        ))
        .id();

    let roster_btn = commands
        .spawn((
            crate::game::roster::RosterToggle,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(6), px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.10, 0.92)),
            BorderColor::all(PANEL_BORDER),
            ChildOf(right_pills),
        ))
        .id();
    commands.spawn((
        super::identity::RosterLabel,
        Text::new(i18n::tr(locale, i18n::TextKey::RosterButton)),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        ChildOf(roster_btn),
    ));

    let help_btn = commands
        .spawn((
            HelpToggleButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(6), px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.10, 0.92)),
            BorderColor::all(PANEL_BORDER),
            ChildOf(right_pills),
        ))
        .id();
    commands.spawn((
        Text::new(i18n::tr(locale, i18n::TextKey::HelpButton)),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        ChildOf(help_btn),
    ));

    let settings_btn = commands
        .spawn((
            SettingsToggleButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(6), px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.10, 0.92)),
            BorderColor::all(PANEL_BORDER),
            ChildOf(right_pills),
        ))
        .id();
    commands.spawn((
        Text::new(i18n::tr(locale, i18n::TextKey::SettingsButton)),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        ChildOf(settings_btn),
    ));

    let identity = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    super::identity::portrait(commands, identity);
    let vitals = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                row_gap: px(5),
                ..default()
            },
            ChildOf(identity),
        ))
        .id();
    let hp_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(16),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(HP_BG),
            BorderColor::all(Color::srgba(0.55, 0.40, 0.22, 0.65)),
            ChildOf(vitals),
        ))
        .id();

    commands.spawn((
        HpFill,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(100),
            ..default()
        },
        BackgroundColor(HP_FILL),
        BackgroundGradient::from(LinearGradient::to_top(vec![
            ColorStop::auto(Color::srgb(0.52, 0.15, 0.11)),
            ColorStop::auto(Color::srgb(0.77, 0.28, 0.19)),
            ColorStop::auto(Color::srgb(0.90, 0.41, 0.27)),
        ])),
        ChildOf(hp_track),
    ));

    commands.spawn((
        HpText,
        Text::new("100 / 100"),
        TextFont::from_font_size(11.5),
        TextColor(Color::WHITE),
        ChildOf(hp_track),
    ));

    let bottom_row = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8),
                ..default()
            },
            ChildOf(vitals),
        ))
        .id();

    let weapon_box = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                flex_grow: 1.0,
                ..default()
            },
            ChildOf(bottom_row),
        ))
        .id();

    let icon_frame = commands
        .spawn((
            Node {
                width: px(38),
                height: px(38),
                padding: UiRect::all(px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.24, 0.19, 0.14, 0.96)),
            BorderColor::all(PANEL_BORDER),
            ChildOf(weapon_box),
        ))
        .id();
    commands.spawn((
        WeaponIcon,
        ImageNode::new(initial_icon),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ChildOf(icon_frame),
    ));

    let weapon_col = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                flex_grow: 1.0,
                ..default()
            },
            ChildOf(weapon_box),
        ))
        .id();

    commands.spawn((
        WeaponNameLabel,
        Text::new("Besta Tupi"),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_IVORY),
        ChildOf(weapon_col),
    ));

    let cd_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(5),
                border_radius: BorderRadius::all(px(2)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
            ChildOf(weapon_col),
        ))
        .id();
    commands.spawn((
        CooldownFill,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(READY_FILL),
        ChildOf(cd_track),
    ));

    let token_pill = commands
        .spawn((
            Node {
                flex_shrink: 0.,
                padding: UiRect::axes(px(7), px(3)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.07, 0.90)),
            BorderColor::all(Color::srgba(0.84, 0.65, 0.25, 0.72)),
            ChildOf(bottom_row),
        ))
        .id();
    commands.spawn((
        TokensLabel,
        TextLayout::default().with_no_wrap(),
        Text::new("0"),
        TextFont::from_font_size(12.0),
        TextColor(TEXT_GOLD),
        ChildOf(token_pill),
    ));

    let navigation = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        CompassLabel,
        Text::new(""),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_MUTED),
        ChildOf(navigation),
    ));

    super::identity::badge(commands, navigation);
    commands.spawn((
        AlertBanner,
        Text::new(""),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        Node {
            display: Display::None,
            ..default()
        },
        ChildOf(root),
    ));
}

pub(super) fn spawn_controls_drawer(commands: &mut Commands, locale: i18n::Locale) {
    let help = commands
        .spawn((
            ControlsDrawer,
            crate::game::map::GameplayHud,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: vw(1.65),
                top: vh(22.0),
                width: px(266),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                padding: UiRect::axes(px(10), px(8)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(6)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.05, 0.04, 0.92)),
            BorderColor::all(PANEL_BORDER),
        ))
        .id();
    commands.spawn((
        ControlsHelpText,
        Text::new(i18n::tr(locale, i18n::TextKey::ControlsHelpBody)),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_MUTED),
        ChildOf(help),
    ));
}
