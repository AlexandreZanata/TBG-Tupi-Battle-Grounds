//! Proximity species Auto-Farm panel & area-hunt autopilot above the Hunter's Bag (`ADR-0030`).

mod autopilot;
mod panel;
mod radar;
#[cfg(test)]
mod tests;

use bevy::prelude::*;
use tbg_world_core::RegionId;

pub(in crate::game) use autopilot::drive_autopilot;
pub(in crate::game) use panel::{setup, update_panel};
pub(in crate::game) use radar::scan_nearby;
#[cfg(test)]
pub(in crate::game) use {autopilot::pick_next_target, radar::scan_species};

pub(in crate::game) const MAX_SPECIES_CARDS: usize = 4;
pub(in crate::game) const DEFAULT_FARM_RADIUS_M: f32 = 28.0;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::game) struct NearbySpecies {
    pub key: String,
    pub label: String,
    pub icon_index: usize,
    pub nearest_entity: (u64, u64),
    pub nearest_dist_m: f32,
    pub count: usize,
}

/// Runtime Auto-Farm state: active target species, 28 m area anchor, and nearby species radar.
#[derive(Resource, Debug)]
pub(in crate::game) struct AutoFarmState {
    pub active_species: Option<String>,
    pub anchor: Option<Vec3>,
    pub radius_m: f32,
    pub nearby: Vec<NearbySpecies>,
    pub last_region: Option<RegionId>,
}

impl Default for AutoFarmState {
    fn default() -> Self {
        Self {
            active_species: None,
            anchor: None,
            radius_m: DEFAULT_FARM_RADIUS_M,
            nearby: Vec::new(),
            last_region: None,
        }
    }
}

impl AutoFarmState {
    pub fn cancel(&mut self) {
        self.active_species = None;
        self.anchor = None;
    }

    pub fn toggle(&mut self, species_key: &str, player_pos: Vec3) -> bool {
        if self.active_species.as_deref() == Some(species_key) {
            self.cancel();
            false
        } else {
            self.active_species = Some(species_key.to_owned());
            self.anchor = Some(player_pos);
            true
        }
    }
}
