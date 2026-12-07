//! Proximity species Auto-Farm panel and hunt autopilot above the Hunter's Bag (ADR-0030,
//! ADR-0049): several species at once, nearest animal first, drops collected on request.

mod autopilot;
mod hunt;
mod panel;
mod radar;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use bevy::prelude::*;
use tbg_world_core::RegionId;

pub(in crate::game) use autopilot::drive_autopilot;
pub(in crate::game) use panel::{setup, update_panel};
pub(in crate::game) use radar::{scan_nearby, species_icon_path};
#[cfg(test)]
pub(in crate::game) use {autopilot::pick_next_target, radar::scan_species};

pub(in crate::game) const MAX_SPECIES_CARDS: usize = 4;
/// How far around the explorer the hunt looks for its species. ADR-0049 centres it on the
/// explorer: a fixed anchor left animals a few metres away unseen once the chase moved on.
pub(in crate::game) const FARM_RADIUS_M: f32 = 40.0;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::game) struct NearbySpecies {
    pub key: String,
    pub label: String,
    pub icon_index: usize,
    pub nearest_entity: (u64, u64),
    pub nearest_dist_m: f32,
    pub count: usize,
}

/// Runtime Auto-Farm state: the hunted species, the drop toggle, panel expansion and the nearby radar.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct AutoFarmState {
    /// Every species being hunted; the nearest live animal of any of them goes first.
    pub species: BTreeSet<String>,
    /// Walk over the loot of each kill before the next hunt ("Coletar itens").
    pub collect: bool,
    /// User toggled the nearby species picker drawer open (`F6` or clicking header).
    pub expanded: bool,
    pub nearby: Vec<NearbySpecies>,
    pub last_region: Option<RegionId>,
    hunt: hunt::Hunt,
}

impl AutoFarmState {
    pub fn hunting(&self) -> bool {
        !self.species.is_empty()
    }

    pub fn cancel(&mut self) {
        self.species.clear();
        self.hunt = hunt::Hunt::default();
    }

    /// Add or remove one species; `false` once nothing is left to hunt.
    pub fn toggle(&mut self, species_key: &str) -> bool {
        if !self.species.remove(species_key) {
            self.species.insert(species_key.to_owned());
        }
        if !self.hunting() {
            self.cancel();
        }
        self.hunting()
    }
}
