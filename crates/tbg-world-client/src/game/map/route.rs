//! Project the movement pilot onto either chart and preview arrival-to-exit legs in future sectors.

use super::{MapScale, MapSketch, TacticalMap, layout::Sheet, window_bounds};
use crate::game::{
    GameCatalog, GameFrame,
    orders::{Order, Orders},
};
use bevy::prelude::*;
use tbg_world_core::Position;

#[derive(Component)]
pub(in crate::game) struct RouteLeg;
#[derive(Default)]
pub(in crate::game) struct RoutePool([Vec<Entity>; 2]);

const BASE_WIDTH: f32 = 32.;

fn meters(p: Position) -> Vec2 {
    Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn draw(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    orders: Res<Orders>,
    state: Res<TacticalMap>,
    sketch: Option<Res<MapSketch>>,
    mut pool: Local<RoutePool>,
    sheets: Query<(Entity, &Sheet)>,
    mut legs: Query<(&mut Node, &mut UiTransform), With<RouteLeg>>,
    mut gizmos: Gizmos,
) {
    let scale = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let active = usize::from(state.open);
    let mut used = 0;
    let tint = Color::srgba(1.0, 0.79, 0.39, 0.9);
    if let Order::MoveTo(goal) = orders.order
        && let Some(local) = frame.entities.iter().find(|p| p.local)
        && let Some(sketch) = sketch
    {
        let start = Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01;
        let pilot = orders.pilot_route();
        let mut at = start;
        for waypoint in pilot {
            let end = meters(*waypoint);
            gizmos.line(
                Vec3::new(at.x, 0.09, at.y),
                Vec3::new(end.x, 0.09, end.y),
                tint,
            );
            at = end;
        }
        let shown = state.chart(&sketch);
        if let Some(id) = catalog.0.region_id(&shown.region)
            && let Some(bounds) = window_bounds(scale, &frame, shown, &catalog.0)
            && let Some((parent, _)) = sheets.iter().find(|(_, s)| s.0 == scale)
        {
            let mut put = |from: Vec2, to: Vec2| {
                let Some((from, to)) = clip(bounds, from, to) else {
                    return;
                };
                let midpoint = ((from + to) * 0.5 - bounds.min) / bounds.size();
                let delta = (to - from) * (scale.extent() / bounds.size().max_element());
                // Stretch a fixed-width quad about its center. A moving route never dirties the UI layout.
                let corner = midpoint * scale.sheet_size(bounds) - Vec2::new(BASE_WIDTH * 0.5, 1.);
                let transform = UiTransform {
                    translation: Val2::px(corner.x, corner.y),
                    scale: Vec2::new(delta.length() / BASE_WIDTH, 1.),
                    rotation: Rot2::radians(delta.y.atan2(delta.x)),
                    ..default()
                };
                if used == pool.0[active].len() {
                    let id = commands
                        .spawn((
                            RouteLeg,
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(0),
                                top: px(0),
                                width: px(BASE_WIDTH),
                                height: px(2),
                                ..default()
                            },
                            transform,
                            ZIndex(1),
                            BackgroundColor(tint),
                            ChildOf(parent),
                        ))
                        .id();
                    pool.0[active].push(id);
                } else if let Ok((mut old, mut tf)) = legs.get_mut(pool.0[active][used]) {
                    if old.display != Display::Flex {
                        old.display = Display::Flex;
                    }
                    tf.set_if_neq(transform);
                }
                used += 1;
            };
            if Some(id) == frame.region_id {
                let mut at = start;
                for p in pilot {
                    let end = meters(*p);
                    put(at, end);
                    at = end;
                }
                if pilot.is_empty() {
                    put(at, meters(goal));
                }
            } else if let Some((Some(entry), target, _)) = orders.travel_preview(id) {
                // Remote wildlife and obstruction detours are planned only after the destination snapshot.
                // A dashed guide distinguishes the intended corridor from the current pilot path.
                let from = meters(entry);
                let to = meters(target);
                let length_px = from.distance(to) * scale.extent() / bounds.size().max_element();
                let count = (length_px / 12.).ceil() as usize;
                for dash in 0..count {
                    let t = dash as f32 / count as f32;
                    let end = (dash as f32 + 0.58) / count as f32;
                    put(from.lerp(to, t), from.lerp(to, end));
                }
            }
        }
    }
    for (index, ids) in pool.0.iter().enumerate() {
        let keep = if index == active { used } else { 0 };
        for id in &ids[keep..] {
            if let Ok((mut n, _)) = legs.get_mut(*id)
                && n.display != Display::None
            {
                n.display = Display::None;
            }
        }
    }
}

/// Clip against the radar window before calculating UI transforms, including a segment with both ends outside.
fn clip(bounds: Rect, start: Vec2, end: Vec2) -> Option<(Vec2, Vec2)> {
    let delta = end - start;
    let (mut near, mut far) = (0_f32, 1_f32);
    for axis in 0..2 {
        if delta[axis].abs() < f32::EPSILON {
            if start[axis] < bounds.min[axis] || start[axis] > bounds.max[axis] {
                return None;
            }
        } else {
            let a = (bounds.min[axis] - start[axis]) / delta[axis];
            let b = (bounds.max[axis] - start[axis]) / delta[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
    }
    (near < far && delta.length_squared() > f32::EPSILON)
        .then(|| (start + near * delta, start + far * delta))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_long_leg_crossing_the_minimap_ends_at_its_rim() {
        let window = Rect::new(-32., -32., 32., 32.);
        let (start, end) = clip(window, Vec2::new(-70., 1.), Vec2::new(70., 1.)).unwrap();
        assert!(
            start.distance(Vec2::new(-32., 1.)) < 0.0001
                && end.distance(Vec2::new(32., 1.)) < 0.0001
        );
        assert!(clip(window, Vec2::splat(40.), Vec2::splat(41.)).is_none());
    }
}
