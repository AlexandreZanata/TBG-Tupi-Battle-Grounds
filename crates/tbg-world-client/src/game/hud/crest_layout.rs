//! UI node builders for the top-left TP-1/FP-3 crest, unit cards, and `[H]` controls drawer.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::crest::{
    AlertBanner, ControlsDrawer, ControlsHelpText, CrestPart, CrestVitals, HelpToggleButton,
    HpFill, HpText, TokensLabel, UnitLabel,
};
use super::theme::{HP_BG, PANEL_BORDER, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED};
use super::viewport::line;
use crate::frontier_ui::{self, BORDER, CARD, GOLD, MOUNT_HEALTH, SURFACE};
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
                min_width: px(22),
                height: px(21),
                flex_shrink: 0.,
                padding: UiRect::horizontal(px(5)),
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
        TextFont::from_font_size(11.5),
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
) -> Entity {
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
            color: Color::srgba(0., 0., 0., 0.78),
        },
        ChildOf(track),
    ));
    track
}

/// Top-left explorer and mount crest adapting cleanly between TP-1 and FP-3 without `BoxShadow`.
pub(super) fn spawn_crest(
    commands: &mut Commands,
    locale: i18n::Locale,
    assets: &AssetServer,
) -> Entity {
    let root = commands
        .spawn((
            CrestPart::Root,
            crate::game::hud::viewport::HudDock::TopLeft,
            RelativeCursorPosition::default(),
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                top: px(14),
                width: px(346),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
        ))
        .id();

    // 1. Sleek top utility bar: TBG ORIGINS emblem + quick keycaps + TC purse + online count.
    let header = commands
        .spawn((
            CrestPart::HeaderBar,
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(6),
                padding: UiRect::axes(px(9), px(4)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(GOLD.with_alpha(0.72)),
            ChildOf(root),
        ))
        .id();

    let brand = commands
        .spawn((
            CrestPart::BrandCluster,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                flex_shrink: 1.,
                min_width: px(0),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        ImageNode::new(assets.load("ui/field-kit/crest.png")),
        Node {
            width: px(18),
            height: px(18),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(brand),
    ));
    commands.spawn((
        Text::new("TBG ORIGINS"),
        TextFont::from_font_size(14.0).with_font(frontier_ui::title_font(assets)),
        TextColor(TEXT_GOLD),
        TextLayout::default().with_no_wrap(),
        ChildOf(brand),
    ));

    let utility = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(5),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(header),
        ))
        .id();
    super::identity::badge(commands, utility);

    let purse = commands
        .spawn((
            Node {
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                column_gap: px(3),
                padding: UiRect::axes(px(5), px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.07, 0.90)),
            BorderColor::all(Color::srgba(0.84, 0.65, 0.25, 0.72)),
            ChildOf(utility),
        ))
        .id();
    commands.spawn((
        ImageNode::new(assets.load("ui/icons/tupi_coin.png")),
        Node {
            width: px(13),
            height: px(13),
            ..default()
        },
        ChildOf(purse),
    ));
    commands.spawn((
        TokensLabel,
        TextLayout::default().with_no_wrap(),
        Text::new("0 TC"),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        ChildOf(purse),
    ));

    keycap(
        commands,
        utility,
        crate::game::roster::RosterToggle,
        super::identity::RosterLabel,
        i18n::tr(locale, i18n::TextKey::RosterButton),
    );
    keycap(
        commands,
        utility,
        HelpToggleButton,
        (),
        i18n::tr(locale, i18n::TextKey::HelpButton),
    );
    keycap(
        commands,
        utility,
        SettingsToggleButton,
        (),
        i18n::tr(locale, i18n::TextKey::SettingsButton),
    );

    // 2. Mount / Primary Unit Card.
    let identity = card(commands, root, CrestPart::MountCard, Display::Flex);
    super::identity::portrait(commands, identity);
    let vitals = commands
        .spawn((
            CrestVitals,
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                row_gap: px(4),
                ..default()
            },
            ChildOf(identity),
        ))
        .id();
    line(
        commands,
        vitals,
        Node {
            width: percent(100),
            ..default()
        },
        UnitLabel,
        i18n::tr(locale, i18n::TextKey::StatusConnecting),
        TextFont::from_font_size(19.5).with_font(frontier_ui::title_font(assets)),
        TEXT_IVORY,
    );
    gauge(
        commands,
        vitals,
        19.,
        HP_BG,
        (HpFill, BackgroundColor(MOUNT_HEALTH)),
        HpText,
        12.5,
    );
    super::progress::spawn_gauge(commands, vitals);

    // 3. Explorer Card (ECO06 server-authoritative vitals + standing badge).
    let explorer = card(commands, root, super::identity::ExplorerCard, Display::None);
    super::identity::explorer_portrait(commands, explorer, assets);
    commands.spawn((
        super::crest::VitalsSlot,
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            display: Display::None,
            ..default()
        },
        ChildOf(explorer),
    ));

    // 4. Conditional transient warning / transit banner (hidden at rest, F8).
    commands.spawn((
        AlertBanner,
        Text::new(""),
        TextFont::from_font_size(12.5),
        TextColor(TEXT_GOLD),
        Node {
            display: Display::None,
            padding: UiRect::axes(px(10), px(5)),
            border: UiRect::all(px(1.0)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(SURFACE),
        BorderColor::all(PANEL_BORDER),
        ChildOf(root),
    ));

    root
}

fn card(commands: &mut Commands, root: Entity, marker: impl Bundle, display: Display) -> Entity {
    commands
        .spawn((
            marker,
            Node {
                display,
                width: percent(100),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(10),
                padding: UiRect::axes(px(9), px(7)),
                border: UiRect::all(px(1.3)),
                border_radius: BorderRadius::all(px(9)),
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
