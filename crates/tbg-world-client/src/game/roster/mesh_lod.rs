//! Rider mesh tiers and projected-height selection of registered colossal wildlife LODs.

use super::super::{
    avatar::{AvatarState, AvatarTarget},
    ik::RiderIkState,
    scene::{Pooled, WorldCamera},
    secondary_motion::AnimLodTier,
    titans::Titan,
};
use crate::assets::{AssetCatalog, AssetInstance, InstanceState, RequestedLod, request_lod};
use bevy::prelude::*;

pub(super) fn select(
    mut commands: Commands,
    riders: Query<(Entity, &AssetInstance, &RiderIkState)>,
) {
    for (entity, instance, ik) in &riders {
        match (instance.lod, ik.lod) {
            (0, AnimLodTier::Far) => request_lod(&mut commands, entity, 1),
            (1, AnimLodTier::Local | AnimLodTier::Near) => request_lod(&mut commands, entity, 0),
            _ => {}
        }
    }
}

/// The thresholds are proportions of viewport height and include hysteresis on both sides.
/// This keeps a silhouette's detail stable through small camera and breathing motions.
fn tier(height: f32, current: usize, last: usize) -> usize {
    let thresholds = [0.38, 0.21, 0.125];
    let last = last.min(thresholds.len());
    let mut tier = current.min(last);
    while tier < last && height < thresholds[tier] * 0.90 {
        tier += 1;
    }
    while tier > 0 && height > thresholds[tier - 1] * 1.10 {
        tier -= 1;
    }
    tier
}

pub(super) fn titans(
    mut commands: Commands,
    catalog: Res<AssetCatalog>,
    camera: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut avatars: Query<
        (
            Entity,
            &mut AssetInstance,
            &AvatarState,
            &AvatarTarget,
            Option<&RequestedLod>,
        ),
        Without<Pooled>,
    >,
) {
    let Ok((camera, view)) = camera.single() else {
        return;
    };
    let Some(size) = camera.logical_viewport_size() else {
        return;
    };
    for (entity, mut instance, state, target, pending) in &mut avatars {
        let Some(titan) = Titan::for_key(instance.id.as_str()) else {
            continue;
        };
        let Some(last) = catalog
            .entry(&instance.id)
            .and_then(|entry| entry.lods.len().checked_sub(1))
        else {
            continue;
        };
        let center = state.shown + Vec3::Y * titan.height * target.scale * 0.5;
        let half = view.up().as_vec3() * titan.height * target.scale * 0.5;
        let projected = camera
            .world_to_viewport(view, center - half)
            .ok()
            .zip(camera.world_to_viewport(view, center + half).ok())
            .map_or(0.0, |(a, b)| a.distance(b) / size.y.max(1.0));
        let desired = tier(projected, instance.lod, last);
        if pending.map_or(instance.lod, |r| r.0) == desired {
            continue;
        }
        if instance.state == InstanceState::Loading && pending.is_none() {
            instance.lod = desired;
        } else {
            request_lod(&mut commands, entity, desired);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_each_available_tier_with_hysteresis() {
        assert_eq!([0.8, 0.29, 0.16, 0.07].map(|h| tier(h, 0, 3)), [0, 1, 2, 3]);
        assert_eq!(tier(0.38, 1, 3), 1);
        assert_eq!(tier(0.38, 0, 3), 0);
        assert_eq!(tier(0.05, 0, 1), 1);
        assert_eq!(tier(0.8, 3, 3), 0);
    }
}
