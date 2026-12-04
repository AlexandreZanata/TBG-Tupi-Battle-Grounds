//! UI node builders for the top-left explorer unit frame and collapsible `[H]` controls drawer.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::crest::{
    AlertBanner, CompassLabel, ControlsDrawer, ControlsHelpText, CooldownFill, HelpToggleButton,
    HpFill, HpText, TokensLabel, UnitLabel, WeaponIcon, WeaponNameLabel,
};
use super::theme::{HP_BG, HP_FILL, PANEL_BORDER, READY_FILL, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED};
use super::viewport::{line, metal_frame};
use crate::game::{i18n, settings::panel::SettingsToggleButton};

const KEYCAP_BG: Color = Color::srgba(0.18, 0.14, 0.10, 0.92);
const GROOVE: Color = Color::srgba(0.86, 0.76, 0.52, 0.16);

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
                min_width: px(22),
                height: px(20),
                flex_shrink: 0.,
                padding: UiRect::horizontal(px(6)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(KEYCAP_BG),
            BorderColor::all(PANEL_BORDER),
            ChildOf(row),
        ))
        .id();
    commands.spawn((
        label,
        Text::new(key),
        TextFont::from_font_size(11.0),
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
            BorderColor::all(Color::srgba(0.55, 0.40, 0.22, 0.65)),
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
                width: px(368),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                padding: UiRect::axes(px(16), px(13)),
                ..default()
            },
        ))
        .id();
    metal_frame(commands, root, assets, "ui/field-kit/crest.png");

    let identity = row(commands, root, 12.);
    super::identity::portrait(commands, identity);
    let vitals = commands
        .spawn((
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
        TextFont::from_font_size(15.0),
        TEXT_IVORY,
    );
    let keys = commands
        .spawn((
            Node {
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                column_gap: px(5),
                ..default()
            },
            ChildOf(head),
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
    gauge(
        commands,
        vitals,
        17.,
        HP_BG,
        (
            HpFill,
            BackgroundColor(HP_FILL),
            BackgroundGradient::from(LinearGradient::to_top(vec![
                ColorStop::auto(Color::srgb(0.52, 0.15, 0.11)),
                ColorStop::auto(Color::srgb(0.77, 0.28, 0.19)),
                ColorStop::auto(Color::srgb(0.90, 0.41, 0.27)),
            ])),
        ),
        HpText,
        11.5,
    );
    super::progress::spawn_gauge(commands, vitals);
    // ECO06: the explorer's and the dinosaur's own health, reputation and healing timers.
    commands.spawn((
        super::crest::VitalsSlot,
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            display: Display::None,
            ..default()
        },
        ChildOf(root),
    ));

    commands.spawn((
        Node {
            width: percent(100),
            height: px(1),
            ..default()
        },
        BackgroundColor(GROOVE),
        ChildOf(root),
    ));

    let arms = row(commands, root, 8.);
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
            BackgroundColor(Color::srgba(0.24, 0.19, 0.14, 0.96)),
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

    let navigation = row(commands, root, 10.);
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
        TextFont::from_font_size(11.5),
        TEXT_MUTED,
    );
    super::identity::badge(commands, navigation);
    // A transient notice may wrap; the sliced frame grows with it.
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

pub(super) fn spawn_controls_drawer(
    commands: &mut Commands,
    locale: i18n::Locale,
    assets: &AssetServer,
) {
    let help = commands
        .spawn((
            ControlsDrawer,
            crate::game::hud::viewport::HudDock::TopLeft,
            crate::game::map::GameplayHud,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: vw(1.65),
                top: vh(29.5),
                width: px(368),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                padding: UiRect::axes(px(16), px(13)),
                display: Display::None,
                ..default()
            },
        ))
        .id();
    metal_frame(commands, help, assets, "ui/field-kit/detail.png");
    commands.spawn((
        ControlsHelpText,
        Text::new(i18n::tr(locale, i18n::TextKey::ControlsHelpBody)),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_MUTED),
        ChildOf(help),
    ));
}
