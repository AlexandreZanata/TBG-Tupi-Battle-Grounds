//! Share the rider animation distance tiers and keep the intermediate band as mesh LOD hysteresis.

use super::super::{ik::RiderIkState, secondary_motion::AnimLodTier};
use crate::assets::{AssetInstance, request_lod};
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
