//! Directional player crest, zone-aware peer markers, creatures and travel destination.

use super::{MapScale, MapSketch, TacticalMap, icons::MapIcons, window_bounds};
use crate::game::{
    GameCatalog, GameFrame, RenderEntity,
    bodies::Bodies,
    orders::{Order, Orders},
};
use bevy::prelude::*;
use tbg_world_core::{Position, content::DefinitionKind, preview_region_key};
use tbg_world_protocol::EntityLife;

const ACTORS: usize = 48;
#[derive(Component)]
pub(in crate::game) struct Mark {
    scale: MapScale,
    slot: usize,
}

pub(super) fn spawn(commands: &mut Commands, parent: Entity, scale: MapScale, icons: &MapIcons) {
    for slot in 0..=ACTORS {
        commands.spawn((
            Mark { scale, slot },
            icons.image("creature"),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            UiTransform::IDENTITY,
            ZIndex(3),
            ChildOf(parent),
        ));
    }
}

struct Symbol {
    at: Vec2,
    key: &'static str,
    angle: f32,
    size: f32,
    priority: u8,
}

fn actor(
    e: &RenderEntity,
    frame: &GameFrame,
    catalog: &GameCatalog,
    bodies: &Bodies,
) -> Option<Symbol> {
    let id = catalog.0.definition_id(e.content_ref)?;
    let (key, size, priority) = if e.local {
        ("player", 21., 9)
    } else if frame.target == Some((e.id, e.generation)) {
        ("target", 19., 8)
    } else if e.life == EntityLife::Parked {
        ("parked", 15., 6)
    } else if matches!(id.kind, DefinitionKind::Mount | DefinitionKind::Rider) {
        let safe = frame
            .region_id
            .and_then(preview_region_key)
            .and_then(|r| catalog.0.region(r))
            .is_some_and(|r| {
                r.is_safe_zone(Position::new(e.x_cm.round() as i32, e.z_cm.round() as i32))
            });
        let protected = (safe && e.pvp_flags & 1 == 0) || e.pvp_flags & 2 != 0;
        let size = if !protected && e.pvp_flags & 1 != 0 {
            21.
        } else {
            17.
        };
        (if protected { "peer" } else { "peer-pvp" }, size, 7)
    } else if catalog
        .0
        .species(id.key)
        .is_some_and(|(r, s)| r.species().iter().all(|t| t.key() != s.key()))
    {
        ("elite", 14., 5)
    } else {
        ("creature", 10., 3)
    };
    let yaw = if e.local {
        std::f32::consts::PI
            - bodies
                .by_key
                .get(&(e.id, e.generation))
                .map_or(e.facing_radians, |b| b.3)
    } else {
        0.
    };
    Some(Symbol {
        at: Vec2::new(e.draw_x_cm, e.draw_z_cm) * 0.01,
        key,
        size,
        priority,
        angle: yaw,
    })
}

pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    sketch: Option<Res<MapSketch>>,
    state: Res<TacticalMap>,
    orders: Res<Orders>,
    bodies: Res<Bodies>,
    icons: Res<MapIcons>,
    mut marks: Query<(
        &Mark,
        &mut Node,
        &mut ImageNode,
        &mut UiTransform,
        &mut ZIndex,
    )>,
) {
    let active = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let Some(window) = sketch
        .as_ref()
        .and_then(|s| window_bounds(active, &frame, s))
    else {
        return;
    };
    let mut actors: Vec<_> = frame
        .entities
        .iter()
        .filter(|e| e.life != EntityLife::Defeated)
        .filter_map(|e| actor(e, &frame, &catalog, &bodies))
        .filter(|a| window.contains(a.at))
        .collect();
    actors.sort_by_key(|a| std::cmp::Reverse(a.priority));
    actors.truncate(ACTORS);
    let goal = match orders.order {
        Order::MoveTo(p) => Some(Symbol {
            at: Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01,
            key: "trail",
            angle: 0.,
            size: 17.,
            priority: 8,
        }),
        _ => None,
    };
    for (mark, mut node, mut image, mut transform, mut z) in &mut marks {
        if mark.scale != active {
            continue;
        }
        let symbol = if mark.slot == ACTORS {
            goal.as_ref().filter(|s| window.contains(s.at))
        } else {
            actors.get(mark.slot)
        };
        let Some(a) = symbol else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let at = (a.at - window.min) / window.size();
        node.display = Display::Flex;
        node.left = percent(at.x * 100.);
        node.top = percent(at.y * 100.);
        node.width = px(a.size);
        node.height = px(a.size);
        let rect = icons.tile(a.key);
        if image.rect != rect {
            image.rect = rect;
        }
        *transform = UiTransform {
            translation: Val2::percent(-50., -50.),
            rotation: Rot2::radians(a.angle),
            ..default()
        };
        z.0 = i32::from(a.priority) + 3;
    }
}
