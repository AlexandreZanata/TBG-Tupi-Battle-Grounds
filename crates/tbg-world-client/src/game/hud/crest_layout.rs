//! UI node builders for the top-left explorer unit frame and collapsible `[H]` controls drawer.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::crest::{
    AlertBanner, CompassLabel, ControlsDrawer, ControlsHelpText, CooldownFill, CrestVitals,
    HelpToggleButton, HpFill, HpText, TokensLabel, UnitLabel, WeaponIcon, WeaponNameLabel,
};
use super::theme::{HP_BG, PANEL_BORDER, READY_FILL, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED};
use super::viewport::line;
use crate::frontier_ui::{self, BORDER, CARD, DEEP, MOUNT_HEALTH, SURFACE};
use crate::game::{i18n, settings::panel::SettingsToggleButton};

/// A brass key cap that toggles one panel; its letter is the keyboard shortcut.
fn keycap(
    commands: &mut Commands,
    row: Entity,
    toggle: impl Bundle,
    label: impl Bundle,
    key: &str,
) {
    let cap = commands
        .spawn((
            toggle,
            RelativeCursorPosition::default(),
            Node {
                min_width: px(28),
                height: px(26),
                flex_shrink: 0.,
                padding: UiRect::horizontal(px(6)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(PANEL_BORDER),
            ChildOf(row),
        ))
        .id();
    commands.spawn((
        label,
        Text::new(key),
        TextFont::from_font_size(13.0),
        TextColor(TEXT_GOLD),
        TextLayout::default().with_no_wrap(),
        ChildOf(cap),
    ));
}

/// A gauge whose caption sits inside the track, so no translation can outgrow it.
pub(in crate::game) fn gauge(
    commands: &mut Commands,
    parent: Entity,
    height: f32,
    track: Color,
    fill: impl Bundle,
    caption: impl Bundle,
    font_size: f32,
) {
    let track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(height),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(track),
            BorderColor::all(BORDER),
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        fill,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(100),
            ..default()
        },
        ChildOf(track),
    ));
    commands.spawn((
        caption,
        Text::new(""),
        TextFont::from_font_size(font_size),
        TextColor(Color::WHITE),
        TextLayout::default().with_no_wrap(),
        TextShadow {
            offset: Vec2::splat(1.),
            color: Color::srgba(0., 0., 0., 0.75),
        },
        ChildOf(track),
    ));
}

fn row(commands: &mut Commands, parent: Entity, gap: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(gap),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// The explorer's unit frame: mount portrait and name, health, the mount's own
/// experience, the weapon in hand and the way to the next passage.
pub(super) fn spawn_crest(
    commands: &mut Commands,
    initial_icon: Handle<Image>,
    locale: i18n::Locale,
    assets: &AssetServer,
) -> Entity {
    let root = commands
        .spawn((
            crate::game::hud::viewport::HudDock::TopLeft,
            RelativeCursorPosition::default(),
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                left: vw(1.2),
                top: vh(2.4),
                width: px(374),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            },
        ))
        .id();
    let identity = card(commands, root, FlexDirection::Row, (), Display::Flex);
    super::identity::portrait(commands, identity);
    let vitals = commands
        .spawn((
            CrestVitals,
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                row_gap: px(5),
                ..default()
            },
            ChildOf(identity),
        ))
        .id();
    let head = row(commands, vitals, 6.);
    line(
        commands,
        head,
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
            ..default()
        },
        UnitLabel,
        i18n::tr(locale, i18n::TextKey::StatusConnecting),
        TextFont::from_font_size(23.).with_font(frontier_ui::title_font(assets)),
        TEXT_IVORY,
    );
    gauge(
        commands,
        vitals,
        21.,
        HP_BG,
        (HpFill, BackgroundColor(MOUNT_HEALTH)),
        HpText,
        14.,
    );
    super::progress::spawn_gauge(commands, vitals);
    // ECO06 uses the authority's independent life values for this card.
    let explorer = card(
        commands,
        root,
        FlexDirection::Row,
        super::identity::ExplorerCard,
        Display::None,
    );
    super::identity::explorer_portrait(commands, explorer, assets);
    commands.spawn((
        super::crest::VitalsSlot,
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            display: Display::None,
            ..default()
        },
        ChildOf(explorer),
    ));

    let instruments = card(commands, root, FlexDirection::Column, (), Display::Flex);
    let arms = row(commands, instruments, 8.);
    let icon_frame = commands
        .spawn((
            Node {
                width: px(34),
                height: px(34),
                flex_shrink: 0.,
                padding: UiRect::all(px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(DEEP),
            BorderColor::all(PANEL_BORDER),
            ChildOf(arms),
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
    let weapon = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                row_gap: px(4),
                ..default()
            },
            ChildOf(arms),
        ))
        .id();
    line(
        commands,
        weapon,
        Node {
            width: percent(100),
            ..default()
        },
        WeaponNameLabel,
        "",
        TextFont::from_font_size(12.0),
        TEXT_IVORY,
    );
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
            ChildOf(weapon),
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
    let purse = commands
        .spawn((
            Node {
                flex_shrink: 0.,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(4),
                padding: UiRect::axes(px(6), px(3)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.07, 0.90)),
            BorderColor::all(Color::srgba(0.84, 0.65, 0.25, 0.72)),
            ChildOf(arms),
        ))
        .id();
    // ADR-0036: the Tupi Coins mark (owner-approved pixel coin) beside the confirmed balance.
    commands.spawn((
        ImageNode::new(assets.load("ui/icons/tupi_coin.png")),
        Node {
            width: px(15),
            height: px(15),
            ..default()
        },
        ChildOf(purse),
    ));
    commands.spawn((
        TokensLabel,
        TextLayout::default().with_no_wrap(),
        Text::new("0 TC"),
        TextFont::from_font_size(12.0),
        TextColor(TEXT_GOLD),
        ChildOf(purse),
    ));

    let navigation = row(commands, instruments, 10.);
    line(
        commands,
        navigation,
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
            ..default()
        },
        CompassLabel,
        "",
        TextFont::from_font_size(13.),
        TEXT_MUTED,
    );
    super::identity::badge(commands, navigation);
    let keys = commands
        .spawn((
            Node {
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                column_gap: px(5),
                ..default()
            },
            ChildOf(navigation),
        ))
        .id();
    keycap(
        commands,
        keys,
        crate::game::roster::RosterToggle,
        super::identity::RosterLabel,
        i18n::tr(locale, i18n::TextKey::RosterButton),
    );
    keycap(
        commands,
        keys,
        HelpToggleButton,
        (),
        i18n::tr(locale, i18n::TextKey::HelpButton),
    );
    keycap(
        commands,
        keys,
        SettingsToggleButton,
        (),
        i18n::tr(locale, i18n::TextKey::SettingsButton),
    );
    // The card grows when a connection or passage message wraps.
    commands.spawn((
        AlertBanner,
        Text::new(""),
        TextFont::from_font_size(13.0),
        TextColor(TEXT_GOLD),
        Node {
            display: Display::None,
            ..default()
        },
        ChildOf(instruments),
    ));
    root
}

fn card(
    commands: &mut Commands,
    root: Entity,
    direction: FlexDirection,
    marker: impl Bundle,
    display: Display,
) -> Entity {
    commands
        .spawn((
            marker,
            Node {
                display,
                width: percent(100),
                flex_direction: direction,
                align_items: if direction == FlexDirection::Row {
                    AlignItems::Center
                } else {
                    AlignItems::Stretch
                },
                column_gap: px(12),
                row_gap: px(6),
                padding: UiRect::axes(px(10), px(8)),
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::radius(),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(PANEL_BORDER),
            ChildOf(root),
        ))
        .id()
}

pub(super) fn spawn_controls_drawer(commands: &mut Commands, locale: i18n::Locale, root: Entity) {
    let help = commands
        .spawn((
            ControlsDrawer,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: percent(100),
                width: percent(100),
                margin: UiRect::top(px(8)),
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::radius(),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                padding: UiRect::axes(px(16), px(13)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(PANEL_BORDER),
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        ControlsHelpText,
        Text::new(i18n::tr(locale, i18n::TextKey::ControlsHelpBody)),
        TextFont::from_font_size(13.),
        TextColor(TEXT_MUTED),
        ChildOf(help),
    ));
}
