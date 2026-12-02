//! Display the existing movement pilot's remaining legs on the ground and in the atlas.

use super::{MapScale, MapSketch, TacticalMap, layout::Sheet};
use crate::game::{
    GameFrame,
    orders::{Order, Orders},
};
use bevy::prelude::*;

#[derive(Component)]
pub(in crate::game) struct RouteLeg;
#[derive(Default)]
pub(in crate::game) struct RoutePool(Vec<Entity>);

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn draw(
    mut commands: Commands,
    frame: Res<GameFrame>,
    orders: Res<Orders>,
    state: Res<TacticalMap>,
    sketch: Option<Res<MapSketch>>,
    mut pool: Local<RoutePool>,
    sheet: Query<(Entity, &Sheet)>,
    mut legs: Query<(&mut Node, &mut UiTransform), With<RouteLeg>>,
    mut gizmos: Gizmos,
) {
    let mut used = 0;
    if matches!(orders.order, Order::MoveTo(_))
        && let Some(local) = frame.entities.iter().find(|p| p.local)
        && let Some(sketch) = sketch
        && let Some((sheet, _)) = sheet.iter().find(|(_, s)| s.0 == MapScale::Full)
    {
        let mut start = Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01;
        let tint = Color::srgba(1.0, 0.79, 0.39, 0.85);
        for waypoint in orders.pilot_route() {
            let end = Vec2::new(waypoint.x_cm as f32, waypoint.z_cm as f32) * 0.01;
            gizmos.line(
                Vec3::new(start.x, 0.09, start.y),
                Vec3::new(end.x, 0.09, end.y),
                tint,
            );
            if state.open {
                if used == pool.0.len() {
                    let id = commands
                        .spawn((
                            RouteLeg,
                            ZIndex(1),
                            Node {
                                position_type: PositionType::Absolute,
                                height: px(2),
                                ..default()
                            },
                            UiTransform::IDENTITY,
                            BackgroundColor(tint),
                            ChildOf(sheet),
                        ))
                        .id();
                    pool.0.push(id);
                }
                if let Ok((mut node, mut tf)) = legs.get_mut(pool.0[used]) {
                    let mid = ((start + end) * 0.5 - sketch.bounds.min) / sketch.bounds.size();
                    let delta = (end - start)
                        * (MapScale::Full.extent() / sketch.bounds.size().max_element());
                    node.left = percent(mid.x * 100.);
                    node.top = percent(mid.y * 100.);
                    node.display = Display::Flex;
                    node.width = px(delta.length());
                    *tf = UiTransform {
                        translation: Val2::percent(-50., -50.),
                        rotation: Rot2::radians(delta.y.atan2(delta.x)),
                        ..default()
                    };
                }
                used += 1;
            }
            start = end;
        }
    }
    for id in &pool.0[used..] {
        if let Ok((mut n, _)) = legs.get_mut(*id)
            && n.display != Display::None
        {
            n.display = Display::None;
        }
    }
}
