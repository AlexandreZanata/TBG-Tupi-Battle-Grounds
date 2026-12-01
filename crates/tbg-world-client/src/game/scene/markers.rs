//! Target ring decal marker updates and screen-space viewport pointer picking.

use bevy::prelude::*;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::super::{GameCatalog, GameFrame, catalog};
use super::{TargetMarker, lifetime, position};

const TARGET_PICK_RADIUS_PX: f32 = 42.0;

pub(in crate::game) fn highlight(
    frame: Res<GameFrame>,
    marker: Single<(&mut Transform, &mut Visibility), With<TargetMarker>>,
) {
    let (mut transform, mut visibility) = marker.into_inner();
    match frame
        .entities
        .iter()
        .find(|entity| frame.target == Some(lifetime(entity)))
    {
        Some(target) => {
            transform.translation = position(target) + Vec3::Y * 0.02;
            *visibility = Visibility::Visible;
        }
        None => *visibility = Visibility::Hidden,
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
    frame
        .entities
        .iter()
        .filter(|entity| entity.life == EntityLife::Live && !entity.local)
        .filter_map(|entity| {
            let definition = catalog.0.definition_id(entity.content_ref)?;
            let creature = definition.kind == DefinitionKind::Creature;
            let scale = catalog::presentation_scale(&catalog.0, entity.content_ref);
            let center = position(entity) + Vec3::Y * 0.65 * scale;
            let screen = camera.world_to_viewport(transform, center).ok()?;
            let distance = screen.distance_squared(cursor);
            let radius = TARGET_PICK_RADIUS_PX * scale;
            (distance <= radius.powi(2)).then_some(((lifetime(entity), creature), distance))
        })
        .min_by(|(_, left), (_, right)| left.total_cmp(right))
        .map(|(target, _)| target)
}
