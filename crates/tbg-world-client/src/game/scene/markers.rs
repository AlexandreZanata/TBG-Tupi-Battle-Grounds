//! Target and follow ring decal marker updates.

use bevy::prelude::*;
use tbg_world_protocol::EntityLife;

use super::super::{
    GameCatalog, GameFrame,
    orders::{Order, Orders},
    world_dressing::Dressing,
};
use super::{FollowMarker, TargetMarker, lifetime, position};

pub(in crate::game) fn highlight(
    frame: Res<GameFrame>,
    orders: Res<Orders>,
    catalog: Res<GameCatalog>,
    ground: Res<Dressing>,
    marker: Single<(&mut Transform, &mut Visibility), (With<TargetMarker>, Without<FollowMarker>)>,
    follow_marker: Single<
        (&mut Transform, &mut Visibility),
        (With<FollowMarker>, Without<TargetMarker>),
    >,
) {
    let (mut transform, mut visibility) = marker.into_inner();
    match frame
        .entities
        .iter()
        .find(|entity| frame.target == Some(lifetime(entity)))
    {
        Some(target) => {
            let root = ground.lift(position(target));
            let slope = Quat::from_rotation_arc(Vec3::Y, ground.normal_at(root.xz()));
            transform.translation = root + slope * Vec3::Y * 0.02;
            let torso = catalog
                .0
                .definition_id(target.content_ref)
                .and_then(|id| catalog.0.species(id.key))
                .filter(|(_, species)| species.attack().is_some_and(|a| a.contact.is_some()));
            transform.scale = torso.map_or(Vec3::ONE, |(_, s)| {
                Vec3::new(
                    s.body_half_width_cm() as f32 / 70.0,
                    s.body_half_length_cm() as f32 / 70.0,
                    1.0,
                )
            });
            transform.rotation = slope
                * Quat::from_rotation_y(target.facing_radians)
                * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            visibility.set_if_neq(Visibility::Visible);
        }
        None => {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }

    let (mut follow_tf, mut follow_vis) = follow_marker.into_inner();
    let follow_target = match orders.order {
        Order::Follow(key) => frame.entities.iter().find(|entity| {
            !entity.local && entity.life != EntityLife::Defeated && lifetime(entity) == key
        }),
        _ => None,
    };
    match follow_target {
        Some(peer) => {
            follow_tf.translation = ground.lift(position(peer)) + Vec3::Y * 0.025;
            follow_vis.set_if_neq(Visibility::Visible);
        }
        None => {
            follow_vis.set_if_neq(Visibility::Hidden);
        }
    }
}
