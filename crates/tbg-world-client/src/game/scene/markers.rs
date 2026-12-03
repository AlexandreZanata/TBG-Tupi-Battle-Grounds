//! Target & follow ring decal marker updates and screen-space viewport pointer picking.

use bevy::prelude::*;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::super::{
    GameCatalog, GameFrame, catalog,
    orders::{Order, Orders},
};
use super::{FollowMarker, TargetMarker, lifetime, position};

const TARGET_PICK_RADIUS_PX: f32 = 42.0;

pub(in crate::game) fn highlight(
    frame: Res<GameFrame>,
    orders: Res<Orders>,
    catalog: Res<GameCatalog>,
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
            transform.translation = position(target) + Vec3::Y * 0.02;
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
            transform.rotation = Quat::from_rotation_y(target.facing_radians)
                * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            *visibility = Visibility::Visible;
        }
        None => *visibility = Visibility::Hidden,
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
            follow_tf.translation = position(peer) + Vec3::Y * 0.025;
            *follow_vis = Visibility::Visible;
        }
        None => *follow_vis = Visibility::Hidden,
    }
}

/// The live entity under the cursor, other than the local character, and
/// whether it is a creature (target) or a player (follow).
pub(in crate::game) fn pointer_target(
    frame: &GameFrame,
    catalog: &GameCatalog,
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
) -> Option<((u64, u64), bool)> {
    let ray = camera.viewport_to_world(transform, cursor).ok()?;
    let mut ordinary: Option<(((u64, u64), bool), f32, f32)> = None;
    let mut colossal: Option<(((u64, u64), bool), f32)> = None;
    for entity in frame
        .entities
        .iter()
        .filter(|e| e.life == EntityLife::Live && !e.local)
    {
        let Some(definition) = catalog.0.definition_id(entity.content_ref) else {
            continue;
        };
        let key = (
            lifetime(entity),
            definition.kind == DefinitionKind::Creature,
        );
        let scale = catalog::presentation_scale(&catalog.0, entity.content_ref);
        let root = position(entity);
        if let Some(titan) = super::super::titans::Titan::for_key(definition.key) {
            if let Some(depth) = titan.pick(&ray, root, entity.facing_radians, scale)
                && colossal.is_none_or(|(_, best)| depth < best)
            {
                colossal = Some((key, depth));
            }
            continue;
        }
        let center = root + Vec3::Y * 0.65 * scale;
        let Ok(screen) = camera.world_to_viewport(transform, center) else {
            continue;
        };
        let distance = screen.distance_squared(cursor);
        if distance <= (TARGET_PICK_RADIUS_PX * scale).powi(2)
            && ordinary.is_none_or(|(_, best, _)| distance < best)
        {
            ordinary = Some((key, distance, (center - ray.origin).dot(*ray.direction)));
        }
    }
    match (ordinary, colossal) {
        (Some((small, _, depth)), Some((large, surface))) => {
            Some(if depth < surface { small } else { large })
        }
        (Some((small, ..)), None) => Some(small),
        (None, Some((large, _))) => Some(large),
        _ => None,
    }
}
