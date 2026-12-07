//! Instrument bezel of the compact map, and the frame, heading and chart both maps share.

use super::{MapScale, markers};
use crate::frontier_ui::{self, BORDER, BRONZE, DEEP, GOLD_BRIGHT, IVORY, MUTED, SURFACE};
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

pub(super) fn label(
    commands: &mut Commands,
    parent: Entity,
    value: &str,
    size: f32,
    color: Color,
) -> Entity {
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
                right: vw(1.2),
                width: px(MapScale::Mini.extent() + 18.),
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(8)),
                row_gap: px(7),
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::radius(),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BRONZE),
        ))
        .id();
    let title = frontier_ui::title_font(&assets);
    commands.insert_resource(super::atlas::TitleFont(title.clone()));
    header(&mut commands, mini, MapScale::Mini, &title);
    let sheet = chart(&mut commands, mini, MapScale::Mini, &icons);
    rose(&mut commands, sheet);
    let margin = commands
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Start,
                row_gap: px(5),
                border: UiRect::top(px(1.)),
                padding: UiRect::top(px(6.)),
                ..default()
            },
            BorderColor::all(BORDER),
            ChildOf(mini),
        ))
        .id();
    let coords = label(&mut commands, margin, "", 13., MUTED);
    commands.entity(coords).insert(Readout(Caption::Location));
    crate::game::hud::lunar::spawn(&mut commands, mini, &mut images);

    super::zones::setup(&mut commands, margin, &icons);
    commands.insert_resource(icons);
}

pub(super) fn header(
    commands: &mut Commands,
    parent: Entity,
    scale: MapScale,
    font: &Handle<Font>,
) {
    let row = commands
        .spawn((
            Node {
                width: percent(100),
                min_height: px(34),
                padding: UiRect::bottom(px(5)),
                border: UiRect::bottom(px(1.)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(4),
                ..default()
            },
            BorderColor::all(BORDER),
            ChildOf(parent),
        ))
        .id();
    let size = if scale == MapScale::Full {
        frontier_ui::TITLE_SIZE
    } else {
        19.
    };
    commands.spawn((
        Readout(Caption::Title(scale)),
        Text::new(""),
        TextFont::from_font_size(size).with_font(font.clone()),
        TextColor(IVORY),
        ChildOf(row),
    ));
    let button = commands
        .spawn((
            Toggle(scale),
            RelativeCursorPosition::default(),
            Node {
                width: px(34),
                height: px(27),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::small_radius(),
                ..default()
            },
            BackgroundColor(DEEP),
            BorderColor::all(BRONZE),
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
        if scale == MapScale::Full { 19. } else { 13. },
        GOLD_BRIGHT,
    );
}

pub(super) fn chart(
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
        let label = label(commands, parent, ch, 14., IVORY);
        commands.entity(label).insert((
            Node {
                position_type: PositionType::Absolute,
                left: percent(x * 100.),
                top: percent(y * 100.),
                ..default()
            },
            UiTransform::from_xy(percent(-50.), percent(-50.)),
            TextShadow {
                offset: Vec2::splat(1.),
                color: DEEP,
            },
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
