//! The minimap (ADR-0025): a painted sketch of the current region shown as
//! a 64 m window around the player, oriented like the camera (up is the
//! world's -Z), with dots for what the view already holds: the player,
//! other players, farm animals, mini-bosses and the forest creature. It
//! uses only the area-of-interest data the client already receives.

use bevy::{
    asset::RenderAssetUsages,
    image::{Image, ImageSampler},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use tbg_world_core::content::{DefinitionKind, RegionDefinition};
use tbg_world_protocol::EntityLife;

use super::{GameCatalog, GameFrame, world_layout::Layout};

/// Sketch resolution in pixels per meter.
const PIXELS_PER_M: f32 = 3.0;
/// The shown window, in meters.
const WINDOW_M: f32 = 64.0;
const PANEL_PX: f32 = 208.0;
const DOTS: usize = 48;

/// What the minimap paints for one region, kept from its world layout.
#[derive(Resource)]
pub(super) struct MapSketch {
    bounds: Rect,
    solids: Vec<Rect>,
    buildings: Vec<Rect>,
    fences: Vec<Rect>,
    plaza: Option<(Vec2, f32)>,
    water: Vec<Rect>,
    paths: Vec<Vec<Vec2>>,
    meadows: Vec<Rect>,
    passages: Vec<Rect>,
    painted: bool,
}

impl MapSketch {
    pub fn new(layout: &Layout, region: &RegionDefinition) -> Self {
        Self {
            bounds: layout.bounds,
            solids: layout.solids.clone(),
            buildings: layout.buildings.clone(),
            fences: layout.fences.clone(),
            plaza: layout.plaza,
            water: layout.water.clone(),
            paths: layout.paths.clone(),
            meadows: layout.meadows.clone(),
            passages: region
                .passages()
                .iter()
                .map(|passage| super::world_layout::rect(passage.trigger()))
                .collect(),
            painted: false,
        }
    }
}

#[derive(Component)]
pub(super) struct MapImage;

#[derive(Component)]
pub(super) struct MapDot(usize);

pub(super) fn setup(mut commands: Commands) {
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(16),
                right: px(16),
                width: px(PANEL_PX),
                height: px(PANEL_PX),
                border: UiRect::all(px(2)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(Color::srgba(0.96, 0.90, 0.74, 0.85)),
            BackgroundColor(Color::srgba(0.05, 0.08, 0.09, 0.9)),
        ))
        .id();
    commands.spawn((
        MapImage,
        ImageNode::default(),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ChildOf(panel),
    ));
    for index in 0..DOTS {
        commands.spawn((
            MapDot(index),
            Node {
                position_type: PositionType::Absolute,
                width: px(6),
                height: px(6),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::MAX,
                display: Display::None,
                ..default()
            },
            BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.7)),
            BackgroundColor(Color::WHITE),
            ChildOf(panel),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    sketch: Option<ResMut<MapSketch>>,
    mut images: ResMut<Assets<Image>>,
    mut map: Single<&mut ImageNode, With<MapImage>>,
    mut dots: Query<(&MapDot, &mut Node, &mut BackgroundColor)>,
) {
    let Some(mut sketch) = sketch else {
        return;
    };
    if !sketch.painted {
        map.image = images.add(paint(&sketch));
        sketch.painted = true;
    }
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let center = Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01;
    let half = WINDOW_M * 0.5;
    let low = (center - half).clamp(
        sketch.bounds.min,
        (sketch.bounds.max - WINDOW_M).max(sketch.bounds.min),
    );
    let window = Rect::from_corners(low, low + WINDOW_M);
    map.rect = Some(Rect::from_corners(
        (window.min - sketch.bounds.min) * PIXELS_PER_M,
        (window.max - sketch.bounds.min) * PIXELS_PER_M,
    ));
    let mut shown = frame
        .entities
        .iter()
        .filter(|entity| entity.life != EntityLife::Defeated)
        .map(|entity| {
            let at = Vec2::new(entity.draw_x_cm, entity.draw_z_cm) * 0.01;
            (
                (at - window.min) / WINDOW_M,
                style(&catalog, entity.content_ref, entity.local),
            )
        })
        .filter(|(at, _)| at.cmpge(Vec2::ZERO).all() && at.cmple(Vec2::ONE).all())
        .collect::<Vec<_>>();
    // The player's own dot draws last, on top.
    shown.sort_by_key(|(_, (_, size, _))| *size as i32);
    for (dot, mut node, mut color) in &mut dots {
        match shown.get(dot.0) {
            Some(&(at, (tint, size, _))) => {
                node.display = Display::Flex;
                node.width = px(size);
                node.height = px(size);
                node.left = px(at.x * PANEL_PX - size * 0.5);
                node.top = px(at.y * PANEL_PX - size * 0.5);
                color.0 = tint;
            }
            None => node.display = Display::None,
        }
    }
}

/// Color, size and label of a dot by kind: self, player, farm, elite, creature.
fn style(catalog: &GameCatalog, content_ref: u16, local: bool) -> (Color, f32, &'static str) {
    if local {
        return (Color::WHITE, 10.0, "you");
    }
    let Some(id) = catalog.0.definition_id(content_ref) else {
        return (Color::srgb(0.7, 0.7, 0.7), 6.0, "unknown");
    };
    match id.kind {
        DefinitionKind::Mount | DefinitionKind::Rider => {
            (Color::srgb(0.36, 0.66, 1.0), 7.0, "player")
        }
        _ if catalog.0.species(id.key).is_some_and(|(region, species)| {
            region
                .species()
                .iter()
                .all(|regular| regular.key() != species.key())
        }) =>
        {
            (Color::srgb(1.0, 0.55, 0.12), 9.0, "elite")
        }
        _ if catalog.0.species(id.key).is_some() => (Color::srgb(0.55, 0.92, 0.42), 6.0, "farm"),
        _ => (Color::srgb(0.95, 0.27, 0.25), 8.0, "creature"),
    }
}

fn paint(sketch: &MapSketch) -> Image {
    let size = (sketch.bounds.size() * PIXELS_PER_M)
        .ceil()
        .as_uvec2()
        .max(UVec2::ONE);
    let mut pixels = Vec::with_capacity((size.x * size.y * 4) as usize);
    for row in 0..size.y {
        for column in 0..size.x {
            let at =
                sketch.bounds.min + (Vec2::new(column as f32, row as f32) + 0.5) / PIXELS_PER_M;
            pixels.extend_from_slice(&color_at(sketch, at));
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

fn color_at(sketch: &MapSketch, at: Vec2) -> [u8; 4] {
    let inside = |areas: &[Rect]| areas.iter().any(|area| area.contains(at));
    if inside(&sketch.water) {
        return [58, 104, 128, 255];
    }
    // Buildings stand out with a warm thatch roof and crisp timber border.
    if let Some(building) = sketch.buildings.iter().find(|area| area.contains(at)) {
        let margin = (at.x - building.min.x)
            .min(building.max.x - at.x)
            .min(at.y - building.min.y)
            .min(building.max.y - at.y);
        return if margin < 0.55 {
            [74, 48, 28, 255]
        } else {
            [188, 138, 70, 255]
        };
    }
    // Wooden pasture fences outline the starter hunting farm.
    if inside(&sketch.fences) {
        return [136, 92, 52, 255];
    }
    if inside(&sketch.solids) {
        return [44, 58, 40, 255];
    }
    if inside(&sketch.passages) {
        return [92, 210, 228, 255];
    }
    if let Some((center, radius)) = sketch.plaza
        && at.distance(center) < radius
    {
        return [184, 154, 110, 255];
    }
    let on_path = sketch
        .paths
        .iter()
        .flat_map(|path| path.windows(2))
        .any(|leg| segment_distance(at, leg[0], leg[1]) < 1.4);
    if on_path {
        return [168, 136, 92, 255];
    }
    if inside(&sketch.meadows) {
        return [112, 150, 70, 255];
    }
    [78, 112, 60, 255]
}

fn segment_distance(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    let leg = end - start;
    let t = ((point - start).dot(leg) / leg.length_squared().max(1e-6)).clamp(0.0, 1.0);
    point.distance(start + leg * t)
}
