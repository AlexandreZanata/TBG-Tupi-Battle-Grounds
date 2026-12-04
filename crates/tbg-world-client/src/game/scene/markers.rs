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
/// First-person aim assist: a body counts as aimed at within this angle (tan 1.6°) of the reticle,
/// so distant animals stay hittable without screen-space snapping.
const AIM_ASSIST_SLOPE: f32 = 0.028;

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

/// Distance from a ray to a segment, and the ray depth at the closest point.
fn ray_to_segment(ray: &Ray3d, a: Vec3, b: Vec3) -> (f32, f32) {
    let d = *ray.direction;
    let e = b - a;
    let w = ray.origin - a;
    let (dd, de, ee) = (d.dot(d), d.dot(e), e.dot(e));
    let (dw, ew) = (d.dot(w), e.dot(w));
    let denominator = dd * ee - de * de;
    let mut s = if denominator > 1e-6 {
        ((de * ew - ee * dw) / denominator).max(0.)
    } else {
        0.
    };
    let u = ((de * s + ew) / ee.max(1e-6)).clamp(0., 1.);
    // Re-project onto the ray once the segment parameter is clamped.
    s = ((a + e * u - ray.origin).dot(d) / dd).max(0.);
    let gap = (ray.origin + d * s).distance(a + e * u);
    (gap, s)
}

/// A creature's body as a horizontal capsule along its facing, from its authored footprint
/// (low animals are hit where they are, not above them); a rider is an upright capsule.
fn body_capsule(
    catalog: &GameCatalog,
    key: &str,
    root: Vec3,
    entity: &crate::game::RenderEntity,
    scale: f32,
) -> (Vec3, Vec3, f32) {
    match catalog.0.species(key) {
        Some((_, species)) => {
            let half_width = (species.body_half_width_cm() as f32 / 100.).max(0.15) * scale;
            let half_length = (species.body_half_length_cm() as f32 / 100.).max(0.2) * scale;
            let axis = Quat::from_rotation_y(entity.facing_radians) * Vec3::Z;
            let center = root + Vec3::Y * half_width * 1.1;
            let reach = (half_length - half_width).max(0.);
            (center - axis * reach, center + axis * reach, half_width)
        }
        None => (
            root + Vec3::Y * 0.25 * scale,
            root + Vec3::Y * 1.05 * scale,
            0.5 * scale,
        ),
    }
}

/// First-person reticle pick: the nearest live body (other than the local character) the
/// reticle ray passes through, with a small angular allowance; titans use their own shape.
/// Returns the entity and whether it is a creature (target) or a player (follow).
pub(in crate::game) fn reticle_target(
    frame: &GameFrame,
    catalog: &GameCatalog,
    ray: Ray3d,
) -> Option<((u64, u64), bool)> {
    let mut best: Option<(((u64, u64), bool), f32)> = None;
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
        let depth = if let Some(titan) = super::super::titans::Titan::for_key(definition.key) {
            titan.pick(&ray, root, entity.facing_radians, scale)
        } else {
            let (a, b, radius) = body_capsule(catalog, definition.key, root, entity, scale);
            let (gap, depth) = ray_to_segment(&ray, a, b);
            (depth > 0.3 && gap <= radius + depth * AIM_ASSIST_SLOPE).then_some(depth)
        };
        if let Some(depth) = depth
            && best.is_none_or(|(_, nearest)| depth < nearest)
        {
            best = Some((key, depth));
        }
    }
    best.map(|(key, _)| key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_through_a_body_hits_and_one_beside_it_misses() {
        let ray = Ray3d::new(Vec3::new(0., 1.6, 0.), Dir3::NEG_Z);
        let (gap, depth) = ray_to_segment(&ray, Vec3::new(0., 0.3, -8.), Vec3::new(0., 1.1, -8.));
        assert!(gap < 0.6 && (depth - 8.).abs() < 0.01, "{gap} {depth}");
        let (gap, _) = ray_to_segment(&ray, Vec3::new(3., 0.3, -8.), Vec3::new(3., 1.1, -8.));
        assert!(gap > 2.9);
        // Behind the eye never counts as ahead.
        let (_, depth) = ray_to_segment(&ray, Vec3::new(0., 0.3, 5.), Vec3::new(0., 1.1, 5.));
        assert!(depth < 0.01);
    }
}
