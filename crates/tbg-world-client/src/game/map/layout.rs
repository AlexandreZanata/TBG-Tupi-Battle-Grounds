//! Instrument bezel of the circular TP-1/FP-3 minimap radar and shared tactical atlas chrome.

use super::{MapScale, markers, radar};
use crate::frontier_ui::{self, BORDER, BRONZE, DEEP, GOLD, GOLD_BRIGHT, IVORY, MUTED, SURFACE};
use bevy::{prelude::*, ui::RelativeCursorPosition, ui_render::prelude::MaterialNode};

#[derive(Component)]
pub(in crate::game) struct MapRoot(pub MapScale);
#[derive(Component)]
pub(in crate::game) struct Sheet(pub MapScale);
#[derive(Component)]
pub(in crate::game) struct Toggle(pub MapScale);
#[derive(Component, Copy, Clone)]
pub(in crate::game) enum AtlasAction {
    Recenter,
    ZoomIn,
    ZoomOut,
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
    RegionInfo,
    RouteButton,
    Recenter,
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
            TextLayout::default().with_no_wrap(),
            ChildOf(parent),
        ))
        .id()
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut radar_materials: ResMut<Assets<radar::RadarMaterial>>,
) {
    let icons = super::icons::MapIcons::new(&assets);
    commands.init_resource::<super::landmarks::PinRegion>();
    let mini_w = MapScale::Mini.extent() + 44.;
    let mini = commands
        .spawn((
            crate::game::hud::viewport::HudDock::TopRight,
            MapRoot(MapScale::Mini),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                right: px(16),
                width: px(mini_w),
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(9), px(7)),
                row_gap: px(5),
                border: UiRect::all(px(1.3)),
                border_radius: BorderRadius::all(px(11)),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BRONZE),
        ))
        .id();
    let title = frontier_ui::title_font(&assets);
    commands.insert_resource(super::atlas::TitleFont(title.clone()));
    header(&mut commands, mini, MapScale::Mini, &title);
    let sheet = radar_chart(&mut commands, mini, &assets, &mut radar_materials, &icons);
    rose(&mut commands, sheet, true);

    let meta_row = commands
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(4),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(mini),
        ))
        .id();
    let coords = label(&mut commands, meta_row, "", 10.5, MUTED);
    commands.entity(coords).insert(Readout(Caption::Location));
    crate::game::hud::lunar::spawn(&mut commands, meta_row, &mut images);

    let footer = commands
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::top(px(1.)),
                padding: UiRect::top(px(5.)),
                ..default()
            },
            BorderColor::all(BORDER),
            ChildOf(mini),
        ))
        .id();
    super::zones::setup(&mut commands, footer, &icons);
    commands.insert_resource(icons);
}

pub(super) fn header(
    commands: &mut Commands,
    parent: Entity,
    scale: MapScale,
    font: &Handle<Font>,
) {
    let mini = scale == MapScale::Mini;
    let row = commands
        .spawn((
            Node {
                width: percent(100),
                min_height: px(if mini { 24. } else { 34. }),
                padding: UiRect::bottom(px(if mini { 4. } else { 5. })),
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
    let title_clip = commands
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(row),
        ))
        .id();
    let size = if mini { 15.5 } else { frontier_ui::TITLE_SIZE };
    commands.spawn((
        Readout(Caption::Title(scale)),
        Text::new(""),
        TextFont::from_font_size(size).with_font(font.clone()),
        TextColor(IVORY),
        TextLayout::default().with_no_wrap(),
        ChildOf(title_clip),
    ));
    let button = commands
        .spawn((
            Toggle(scale),
            RelativeCursorPosition::default(),
            Node {
                width: px(if mini { 26. } else { 34. }),
                height: px(if mini { 22. } else { 27. }),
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
        if mini { "M" } else { "×" },
        if mini { 11.5 } else { 19. },
        GOLD_BRIGHT,
    );
}

fn radar_chart(
    commands: &mut Commands,
    parent: Entity,
    assets: &AssetServer,
    radar_materials: &mut Assets<radar::RadarMaterial>,
    icons: &super::icons::MapIcons,
) -> Entity {
    let extent = MapScale::Mini.extent();
    let mat = radar::create_material(assets, radar_materials, GOLD);
    let sheet = commands
        .spawn((
            Sheet(MapScale::Mini),
            RelativeCursorPosition::default(),
            MaterialNode(mat),
            Node {
                position_type: PositionType::Relative,
                width: px(extent),
                height: px(extent),
                border_radius: BorderRadius::MAX,
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    markers::spawn(commands, sheet, MapScale::Mini, icons);
    sheet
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
            BackgroundColor(super::fog::ATLAS_UNKNOWN),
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
    rose(commands, sheet, false);
    sheet
}

fn rose(commands: &mut Commands, parent: Entity, circular: bool) {
    let pad = if circular { 0.065 } else { 0.04 };
    let size = if circular { 10.5 } else { 14.0 };
    for (ch, x, y) in [
        ("N", 0.5, pad),
        ("S", 0.5, 1.0 - pad),
        ("E", 1.0 - pad, 0.5),
        ("W", pad, 0.5),
    ] {
        let lbl = label(commands, parent, ch, size, GOLD_BRIGHT);
        commands.entity(lbl).insert((
            Node {
                position_type: PositionType::Absolute,
                left: percent(x * 100.),
                top: percent(y * 100.),
                padding: UiRect::horizontal(px(if circular { 3. } else { 0. })),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(if circular {
                Color::srgba(0.04, 0.08, 0.07, 0.72)
            } else {
                Color::NONE
            }),
            UiTransform::from_xy(percent(-50.), percent(-50.)),
            TextShadow {
                offset: Vec2::splat(1.),
                color: DEEP,
            },
            ZIndex(12),
        ));
        match ch {
            "E" => {
                commands.entity(lbl).insert(Readout(Caption::East));
            }
            "W" => {
                commands.entity(lbl).insert(Readout(Caption::West));
            }
            _ => {}
        }
    }
}
