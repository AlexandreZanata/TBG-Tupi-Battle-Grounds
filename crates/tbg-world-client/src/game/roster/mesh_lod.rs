//! Rider mesh tiers and projected-height selection of colossal and prehistoric wildlife LODs.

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

/// Projected size in meters of each Prehistoric Wildlife species (ADR-0042) at scale 1: the LOD0
/// standing height, or half the snout-to-tail length when larger, so a long low animal keeps its
/// detail as long as a tall one with the same screen footprint.
fn wildlife_size(id: &str) -> Option<f32> {
    Some(match id {
        "gasparinisaura" => 0.85,
        "jakapil" => 0.80,
        "buitreraptor" => 0.90,
        "mussaurus" => 2.80,
        "bauruemys" => 0.56,
        "campinasuchus" => 1.10,
        "austroraptor" => 2.52,
        "stegouros" => 1.25,
        "secernosaurus" => 2.02,
        "aucasaurus" => AUCASAURUS,
        "aucasaurus_alpha" => AUCASAURUS * 1.1,
        _ => return None,
    })
}

const AUCASAURUS: f32 = 3.0;

fn silhouette(id: &str) -> Option<f32> {
    Titan::for_key(id)
        .map(|titan| titan.height)
        .or_else(|| wildlife_size(id))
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
        let Some(height) = silhouette(instance.id.as_str()) else {
            continue;
        };
        let Some(last) = catalog
            .entry(&instance.id)
            .and_then(|entry| entry.lods.len().checked_sub(1))
        else {
            continue;
        };
        let center = state.shown + Vec3::Y * height * target.scale * 0.5;
        let half = view.up().as_vec3() * height * target.scale * 0.5;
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

    #[test]
    fn prehistoric_wildlife_has_a_projected_size() {
        for id in [
            "gasparinisaura",
            "jakapil",
            "buitreraptor",
            "mussaurus",
            "bauruemys",
            "campinasuchus",
            "austroraptor",
            "stegouros",
            "secernosaurus",
            "aucasaurus",
            "aucasaurus_alpha",
        ] {
            assert!(silhouette(id).is_some_and(|size| size > 0.3), "{id}");
        }
        assert_eq!(silhouette("capybara"), None);
    }
}
