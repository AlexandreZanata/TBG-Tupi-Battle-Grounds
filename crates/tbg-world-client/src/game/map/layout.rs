//! Instrument bezel, north-up map frames, atlas marginalia and live marker pools.

use super::{MapScale, markers};
use crate::game::hud::theme::{CARD_BG, PANEL_BG, PANEL_BORDER, TEXT_GOLD, TEXT_IVORY};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component)]
pub(in crate::game) struct MapRoot(pub MapScale);
#[derive(Component)]
pub(in crate::game) struct Sheet(pub MapScale);
#[derive(Component)]
pub(in crate::game) struct Toggle(pub MapScale);
#[derive(Component, Copy, Clone)]
pub(in crate::game) enum SectorAction {
    Previous,
    Next,
    Travel,
    Button,
}
#[derive(Component)]
pub(in crate::game) struct Readout(pub(super) Caption);
pub(super) enum Caption {
    Title(MapScale),
    Location,
    Hint,
    East,
    West,
    SectorInfo,
    RouteButton,
    SectorTravel,
}

fn label(commands: &mut Commands, parent: Entity, value: &str, size: f32, color: Color) -> Entity {
    commands
        .spawn((
            Text::new(value),
            TextFont::from_font_size(size),
            TextColor(color),
            ChildOf(parent),
        ))
        .id()
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    let icons = super::icons::MapIcons::new(&assets);
    commands.init_resource::<super::landmarks::PinRegion>();
    let mini = commands
        .spawn((
            crate::game::hud::viewport::HudDock::TopRight,
            MapRoot(MapScale::Mini),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: vh(2.4),
                right: vw(1.1),
                width: px(214),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(8)),
                row_gap: px(4),
                border: UiRect::all(px(1.)),
                ..default()
            },
        ))
        .id();
    crate::game::hud::viewport::metal_frame(&mut commands, mini, &assets, "ui/field-kit/map.png");
    header(&mut commands, mini, MapScale::Mini);
    let sheet = chart(&mut commands, mini, MapScale::Mini, &icons);
    rose(&mut commands, sheet);
    let coords = label(&mut commands, mini, "", 10., TEXT_IVORY);
    commands.entity(coords).insert(Readout(Caption::Location));
    crate::game::hud::lunar::spawn(&mut commands, mini, &mut images);

    let overlay = commands
        .spawn((
            MapRoot(MapScale::Full),
            RelativeCursorPosition::default(),
            GlobalZIndex(80),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.018, 0.030, 0.026, 0.72)),
        ))
        .id();
    let panel = commands
        .spawn((
            crate::game::hud::viewport::HudDock::ModalCentre,
            Node {
                padding: UiRect::all(px(18)),
                row_gap: px(12),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(overlay),
        ))
        .id();
    crate::game::hud::viewport::metal_frame(
        &mut commands,
        panel,
        &assets,
        "ui/field-kit/satchel.png",
    );
    header(&mut commands, panel, MapScale::Full);
    let row = commands
        .spawn((
            Node {
                column_gap: px(16),
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    chart(&mut commands, row, MapScale::Full, &icons);
    let side = commands
        .spawn((
            Node {
                width: px(209),
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::left(px(1.)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(PANEL_BORDER),
            ChildOf(row),
        ))
        .id();
    sector_controls(&mut commands, side);
    super::legend::setup(&mut commands, side, &icons);
    let hint = label(&mut commands, panel, "", 12., TEXT_GOLD);
    commands.entity(hint).insert(Readout(Caption::Hint));
    super::zones::setup(&mut commands, mini, &icons);
    commands.insert_resource(icons);
}

fn sector_controls(commands: &mut Commands, parent: Entity) {
    let row = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(4),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    for (action, text) in [
        (SectorAction::Previous, "‹"),
        (SectorAction::Travel, ""),
        (SectorAction::Next, "›"),
    ] {
        let travel = matches!(action, SectorAction::Travel);
        let button = commands
            .spawn((
                action,
                RelativeCursorPosition::default(),
                Node {
                    min_width: px(26),
                    height: px(26),
                    flex_grow: if travel { 1. } else { 0. },
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(PANEL_BORDER),
                ChildOf(row),
            ))
            .id();
        let caption = label(
            commands,
            button,
            text,
            if travel { 12. } else { 18. },
            TEXT_GOLD,
        );
        if travel {
            commands
                .entity(caption)
                .insert(Readout(Caption::SectorTravel));
        }
    }
    let preference = commands
        .spawn((
            SectorAction::Button,
            RelativeCursorPosition::default(),
            Node {
                width: percent(100),
                height: px(21),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let text = label(commands, preference, "", 11., TEXT_GOLD);
    commands.entity(text).insert(Readout(Caption::RouteButton));
    let info = label(commands, parent, "", 11., TEXT_IVORY);
    commands.entity(info).insert(Readout(Caption::SectorInfo));
}

fn header(commands: &mut Commands, parent: Entity, scale: MapScale) {
    let row = commands
        .spawn((
            Node {
                width: percent(100),
                min_height: px(24),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(4),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let title = label(
        commands,
        row,
        "",
        if scale == MapScale::Full { 23. } else { 12. },
        TEXT_IVORY,
    );
    commands
        .entity(title)
        .insert(Readout(Caption::Title(scale)));
    let button = commands
        .spawn((
            Toggle(scale),
            RelativeCursorPosition::default(),
            Node {
                width: px(34),
                height: px(22),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(PANEL_BORDER),
            ChildOf(row),
        ))
        .id();
    label(
        commands,
        button,
        if scale == MapScale::Full {
            "×"
        } else {
            "M ↑"
        },
        12.,
        TEXT_GOLD,
    );
}

fn chart(
    commands: &mut Commands,
    parent: Entity,
    scale: MapScale,
    icons: &super::icons::MapIcons,
) -> Entity {
    let extent = scale.extent();
    let sheet = commands
        .spawn((
            Sheet(scale),
            RelativeCursorPosition::default(),
            ImageNode::default(),
            Node {
                position_type: PositionType::Relative,
                width: px(extent),
                height: px(extent),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    markers::spawn(commands, sheet, scale, icons);
    sheet
}

fn rose(commands: &mut Commands, parent: Entity) {
    for (ch, x, y) in [
        ("N", 0.5, 0.04),
        ("S", 0.5, 0.96),
        ("E", 0.96, 0.5),
        ("W", 0.04, 0.5),
    ] {
        let label = label(commands, parent, ch, 10., TEXT_IVORY);
        commands.entity(label).insert((
            Node {
                position_type: PositionType::Absolute,
                left: percent(x * 100.),
                top: percent(y * 100.),
                ..default()
            },
            UiTransform::from_xy(percent(-50.), percent(-50.)),
            ZIndex(12),
        ));
        match ch {
            "E" => {
                commands.entity(label).insert(Readout(Caption::East));
            }
            "W" => {
                commands.entity(label).insert(Readout(Caption::West));
            }
            _ => {}
        }
    }
}
