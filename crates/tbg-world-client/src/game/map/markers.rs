//! Directional player crest, zone-aware peer markers, creatures and travel destination.

use super::{MapScale, MapSketch, TacticalMap, fog, icons::MapIcons, in_radar_disc, window_bounds};
use crate::game::{
    GameCatalog, GameFrame, RenderEntity,
    bodies::Bodies,
    orders::{Order, Orders},
};
use bevy::prelude::*;
use tbg_world_core::{Position, RegionId, content::DefinitionKind};
use tbg_world_protocol::EntityLife;

const ACTORS: usize = 56;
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
                left: px(0),
                top: px(0),
                display: Display::None,
                ..default()
            },
            UiTransform::IDENTITY,
            ZIndex(3),
            ChildOf(parent),
        ));
    }
}

pub(in crate::game) struct Symbol {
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
            .and_then(|id| catalog.0.region_by_id(id))
            .is_some_and(|r| {
                r.is_protected_zone(Position::new(e.x_cm.round() as i32, e.z_cm.round() as i32))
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
    mut actors: Local<Vec<Symbol>>,
    mut marks: Query<(
        &Mark,
        &ComputedNode,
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
    let Some(local) = sketch else { return };
    let shown = &*local;
    let Some(id) = catalog.0.region_id(&shown.region) else {
        return;
    };
    let Some(window) = window_bounds(&state, active, &frame, shown, &catalog.0) else {
        return;
    };
    let here = Some(id) == frame.region_id;
    let fog = fog::FogView::from_frame(id, shown.bounds, frame.discovery.as_deref());
    actors.clear();
    actors.extend(
        frame
            .entities
            .iter()
            .filter(|e| here && e.life != EntityLife::Defeated)
            .filter_map(|e| {
                let sym = actor(e, &frame, &catalog, &bodies)?;
                // ADR-0064 (Proposed): live markers show only inside cells actually walked
                // (even when a regional chart was purchased); local player is always visible.
                (e.local || fog.is_walked(sym.at)).then_some(sym)
            })
            .filter(|a| in_radar_disc(active, window, a.at)),
    );
    // ADR-0057 / ADR-0064: plot active/scheduled world events only where walked.
    if let Some(events) = frame.world_events.as_deref()
        && let Some(current) = catalog.0.region_by_id(id)
    {
        for event in &events.events {
            let Some(event_region) = RegionId::new(u64::from(event.region_id)) else {
                continue;
            };
            if !matches!(event.state, 1 | 2) || (active == MapScale::Mini && event_region != id) {
                continue;
            }
            let Some(region) = catalog.0.region_by_id(event_region) else {
                continue;
            };
            let local = Vec2::new(event.x_cm as f32, event.z_cm as f32) * 0.01;
            let at = local + super::viewport::world_offset(region)
                - super::viewport::world_offset(current);
            let bounds = crate::game::world_layout::rect(region.bounds());
            let discovery =
                fog::FogView::from_frame(event_region, bounds, frame.discovery.as_deref());
            if in_radar_disc(active, window, at) && discovery.is_walked(local) {
                actors.push(Symbol {
                    at,
                    key: "world_event_center",
                    angle: 0.,
                    size: 22.,
                    priority: 8,
                });
            }
        }
    }
    // ADR-0057 / ADR-0064: plot physical PvP loot bags only where walked.
    if here && let Some(bags) = frame.loot_bags.as_deref() {
        for bag in &bags.bags {
            let at = Vec2::new(bag.x_cm as f32, bag.z_cm as f32) * 0.01;
            if in_radar_disc(active, window, at) && fog.is_walked(at) {
                actors.push(Symbol {
                    at,
                    key: "pvp",
                    angle: 0.,
                    size: 18.,
                    priority: 7,
                });
            }
        }
    }
    actors.sort_by_key(|a| std::cmp::Reverse(a.priority));
    actors.truncate(ACTORS);
    let destination = orders
        .travel_preview(id)
        .map(|(_, goal, gate)| (goal, gate))
        .or_else(|| {
            if let Order::MoveTo(point) = orders.order
                && here
            {
                Some((point, false))
            } else {
                None
            }
        });
    let remote_goal = if active == MapScale::Full
        && let Some(here) = catalog.0.region_by_id(id)
    {
        catalog
            .0
            .regions()
            .iter()
            .filter(|region| region.key() != &local.region)
            .find_map(|region| {
                let (_, point, gate) = orders.travel_preview(catalog.0.region_id(region.key())?)?;
                if gate {
                    return None;
                }
                let at = super::viewport::meters(point) + super::viewport::world_offset(region)
                    - super::viewport::world_offset(here);
                window.contains(at).then_some((at, false))
            })
    } else {
        None
    };
    let goal = remote_goal
        .or_else(|| {
            destination.map(|(point, crossing)| {
                let portal = crossing
                    && catalog.0.region_by_id(id).is_some_and(|region| {
                        region
                            .passages()
                            .iter()
                            .any(|passage| passage.is_portal() && passage.trigger().contains(point))
                    });
                (super::viewport::meters(point), portal)
            })
        })
        .map(|(at, gate)| Symbol {
            at,
            key: if gate { "passage" } else { "trail" },
            angle: 0.,
            size: 19.,
            priority: 8,
        });
    for (mark, computed, mut node, mut image, transform, mut z) in &mut marks {
        if mark.scale != active {
            continue;
        }
        let symbol = if mark.slot == ACTORS {
            goal.as_ref()
                .filter(|s| active == MapScale::Mini || window.contains(s.at))
        } else {
            actors.get(mark.slot)
        };
        let Some(a) = symbol else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let mut at = (a.at - window.min) / window.size();
        if active == MapScale::Mini && mark.slot == ACTORS {
            at = (at - Vec2::splat(0.5)).clamp_length_max(0.42) + Vec2::splat(0.5);
        }
        place(active, window, at, a, computed, node, transform);
        let rect = icons.tile(a.key);
        if image.rect != rect {
            image.rect = rect;
        }
        z.set_if_neq(ZIndex(i32::from(a.priority) + 3));
    }
}

fn place(
    scale: MapScale,
    window: Rect,
    at: Vec2,
    symbol: &Symbol,
    computed: &ComputedNode,
    mut node: Mut<Node>,
    mut transform: Mut<UiTransform>,
) {
    let size = px(symbol.size);
    if node.display != Display::Flex || node.width != size || node.height != size {
        node.display = Display::Flex;
        node.width = size;
        node.height = size;
    }
    transform.set_if_neq(scale.centered_icon(window, at, symbol.size, symbol.angle, computed));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_a_map_marker_preserves_its_layout_and_center_on_both_scales() {
        let region = Rect::new(-20.0, -40.0, 60.0, 0.0);
        let mut world = World::new();
        let id = world
            .spawn((
                Node {
                    display: Display::None,
                    ..default()
                },
                UiTransform::IDENTITY,
            ))
            .id();
        let mut query = world.query::<(&mut Node, &mut UiTransform)>();
        let mut actor = Symbol {
            at: Vec2::ZERO,
            size: 21.0,
            angle: 0.0,
            key: "player",
            priority: 9,
        };
        for scale in [MapScale::Mini, MapScale::Full] {
            for dpi in [1.0_f32, 1.5, 2.0] {
                let diameter = Vec2::splat((actor.size * dpi).round());
                let computed = ComputedNode {
                    size: diameter,
                    inverse_scale_factor: dpi.recip(),
                    ..default()
                };
                let (node, xform) = query.get_mut(&mut world, id).unwrap();
                place(
                    scale,
                    region,
                    Vec2::splat(0.5),
                    &actor,
                    &computed,
                    node,
                    xform,
                );
                world.clear_trackers();
                let at = Vec2::new(0.725, 0.3);
                actor.angle = 0.87;
                let (node, xform) = query.get_mut(&mut world, id).unwrap();
                place(scale, region, at, &actor, &computed, node, xform);
                assert!(!world.get_mut::<Node>(id).unwrap().is_changed());
                let transform = world.get::<UiTransform>(id).unwrap();
                assert_eq!(transform.rotation, Rot2::radians(actor.angle));
                let offset = transform.translation.resolve(
                    dpi,
                    diameter,
                    Vec2::new(1920., 1080.),
                    default(),
                    default(),
                );
                let sheet = Vec2::new(scale.extent(), scale.extent() * 0.5) * dpi;
                assert!((offset + diameter * 0.5).distance((at * sheet).round()) < 1e-4);
            }
        }
    }
}
