//! Priority-ordered live actors, destination and location marks for the two map scales.

use super::places::Place;
use super::{MapScale, MapSketch, TacticalMap, window_bounds};
use crate::game::{
    GameCatalog, GameFrame, RenderEntity,
    i18n::Locale,
    orders::{Order, Orders},
    settings::SettingsState,
};
use bevy::prelude::*;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

// The local explorer and selected target get slots before the crowd.
const ACTORS: usize = 48;
const PLACES: usize = 8;

#[derive(Component)]
pub(in crate::game) struct Mark {
    scale: MapScale,
    kind: Kind,
}
enum Kind {
    Actor(usize),
    Place(usize),
    Goal,
}

pub(super) fn spawn(commands: &mut Commands, parent: Entity, scale: MapScale) {
    for kind in (0..PLACES)
        .map(Kind::Place)
        .chain((0..ACTORS).map(Kind::Actor))
        .chain([Kind::Goal])
    {
        let callout = matches!(kind, Kind::Place(_)) && scale == MapScale::Full;
        let mut entity = commands.spawn((
            Mark { scale, kind },
            Text::new(""),
            TextColor(Color::WHITE),
            TextFont::from_font_size(13.),
            TextShadow {
                offset: Vec2::splat(0.9),
                color: Color::srgba(0., 0., 0., 0.62),
            },
            TextLayout::default().with_no_wrap(),
            UiTransform::IDENTITY,
            ZIndex(0),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                padding: if callout {
                    UiRect::axes(px(5), px(2))
                } else {
                    UiRect::ZERO
                },
                border: if callout {
                    UiRect::all(px(1))
                } else {
                    UiRect::ZERO
                },
                border_radius: BorderRadius::all(px(2)),
                ..default()
            },
            ChildOf(parent),
        ));
        if callout {
            entity.insert((
                BackgroundColor(Color::srgba(0.045, 0.074, 0.062, 0.94)),
                BorderColor::all(Color::srgba(0.73, 0.67, 0.48, 0.62)),
            ));
        }
    }
}

struct Symbol {
    at: Vec2,
    text: &'static str,
    color: Color,
    angle: f32,
    size: f32,
    priority: u8,
}

fn actor(
    e: &RenderEntity,
    frame: &GameFrame,
    catalog: &GameCatalog,
    bodies: &crate::game::bodies::Bodies,
) -> Option<Symbol> {
    let id = catalog.0.definition_id(e.content_ref)?;
    let (text, color, size, priority) = if e.local {
        ("▲", Color::WHITE, 18., 9)
    } else if frame.target == Some((e.id, e.generation)) {
        ("◊", Color::srgb_u8(255, 217, 113), 21., 8)
    } else if e.life == EntityLife::Parked {
        ("□", Color::srgb_u8(237, 215, 176), 14., 6)
    } else if matches!(id.kind, DefinitionKind::Mount | DefinitionKind::Rider) {
        ("●", Color::srgb_u8(102, 225, 248), 12., 7)
    } else if catalog
        .0
        .species(id.key)
        .is_some_and(|(r, s)| r.species().iter().all(|regular| regular.key() != s.key()))
    {
        ("♦", Color::srgb_u8(255, 179, 94), 15., 5)
    } else {
        ("•", Color::srgb_u8(220, 224, 169), 13., 3)
    };
    // Rest facing +Z is south. UI angles increase clockwise from north.
    let angle = if e.local {
        std::f32::consts::PI
            - bodies
                .by_key
                .get(&(e.id, e.generation))
                .map_or(e.facing_radians, |(_, _, _, yaw)| *yaw)
    } else {
        0.
    };
    Some(Symbol {
        at: Vec2::new(e.draw_x_cm, e.draw_z_cm) * 0.01,
        text,
        color,
        size,
        priority,
        angle,
    })
}

fn tag(locale: Locale, kind: Place, full: bool) -> String {
    if full {
        format!("{} {}", kind.symbol(), kind.name(locale))
    } else {
        kind.symbol().to_string()
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    bodies: Res<crate::game::bodies::Bodies>,
    sketch: Option<Res<MapSketch>>,
    state: Res<TacticalMap>,
    settings: Res<SettingsState>,
    orders: Res<Orders>,
    time: Res<Time>,
    mut marks: Query<(
        &Mark,
        &mut Node,
        &mut UiTransform,
        &mut Text,
        &mut TextColor,
        &mut TextFont,
        &mut ZIndex,
    )>,
) {
    let locale = settings.active_locale();
    let active = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let window = sketch
        .as_ref()
        .and_then(|s| window_bounds(active, &frame, s));
    let mut actors: Vec<_> = frame
        .entities
        .iter()
        .filter(|e| e.life != EntityLife::Defeated)
        .filter_map(|e| actor(e, &frame, &catalog, &bodies))
        .filter(|a| window.is_some_and(|w| w.contains(a.at)))
        .collect();
    actors.sort_by_key(|a| std::cmp::Reverse(a.priority));
    actors.truncate(ACTORS);
    for (mark, mut node, mut transform, mut text, mut color, mut font, mut layer) in &mut marks {
        if mark.scale != active {
            continue;
        }
        let Some((window, sketch)) = window.zip(sketch.as_deref()) else {
            node.display = Display::None;
            continue;
        };
        let full = active == MapScale::Full;
        let (at, label, tint, size, angle, z, caption) = match mark.kind {
            Kind::Actor(i) => match actors.get(i) {
                Some(a) => (
                    a.at,
                    a.text.to_owned(),
                    a.color,
                    a.size,
                    a.angle,
                    i32::from(a.priority) + 2,
                    false,
                ),
                None => {
                    node.display = Display::None;
                    continue;
                }
            },
            Kind::Place(i) => match sketch.places.get(i) {
                Some(p) if window.contains(p.at) => {
                    let size = if full { 12.5 } else { 14. };
                    let tint = if p.kind == Place::Passage {
                        p.kind
                            .color()
                            .with_alpha(0.82 + 0.18 * (time.elapsed_secs() * 4.).sin())
                    } else {
                        p.kind.color()
                    };
                    (p.at, tag(locale, p.kind, full), tint, size, 0., 2, full)
                }
                _ => {
                    node.display = Display::None;
                    continue;
                }
            },
            Kind::Goal => {
                if let Order::MoveTo(p) = orders.order {
                    let at = Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01;
                    if !window.contains(at) {
                        node.display = Display::None;
                        continue;
                    }
                    (
                        at,
                        "×".to_owned(),
                        Color::srgb_u8(255, 222, 139),
                        19.,
                        0.,
                        10,
                        false,
                    )
                } else {
                    node.display = Display::None;
                    continue;
                }
            }
        };
        let pos = (at - window.min) / window.size();
        node.display = Display::Flex;
        node.left = percent(pos.x * 100.);
        node.top = percent(pos.y * 100.);
        // Place names extend inwards and sit just above their ground marker.
        let align = if caption {
            if pos.x > 0.65 {
                -94.
            } else if pos.x < 0.35 {
                -6.
            } else {
                -50.
            }
        } else {
            -50.
        };
        *transform = UiTransform {
            translation: Val2::new(percent(align), percent(if caption { -114. } else { -50. })),
            rotation: Rot2::radians(angle),
            ..default()
        };
        if text.0 != label {
            text.0 = label;
        }
        if color.0 != tint {
            color.0 = tint;
        }
        if font.font_size != FontSize::Px(size) {
            font.font_size = FontSize::Px(size);
        }
        layer.0 = z;
    }
}
