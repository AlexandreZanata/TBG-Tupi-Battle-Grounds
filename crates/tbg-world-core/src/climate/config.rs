//! Bounded, catalog-authored climate timing and logical regional geography.

use serde::Deserialize;

use super::{LunarTuning, MAX_DAY_DURATION_MS, MIN_DAY_DURATION_MS, VIRTUAL_DAY_MS};
use crate::content::RegionDefinition;

pub const CLIMATE_ALGORITHM_VERSION: u16 = 1;

/// C014 checks the manifest header, content hash and region references before activation.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClimateConfig {
    pub(crate) schema_version: u16,
    pub(crate) id: String,
    algorithm_version: u16,
    revision: u32,
    day_duration_ms: u64,
    initial_phase_virtual_ms: u64,
    lunar_cycle_days: u8,
    lunar: Option<LunarTuning>,
    pub(super) window_ms: u64,
    pub(super) transition_ms: u64,
    pub(super) front_step: [i32; 2],
    pub(super) regions: Vec<RegionalClimate>,
}

impl ClimateConfig {
    pub fn algorithm_version(&self) -> u16 {
        self.algorithm_version
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn day_duration_ms(&self) -> u64 {
        self.day_duration_ms
    }

    pub fn initial_phase_virtual_ms(&self) -> u64 {
        self.initial_phase_virtual_ms
    }

    pub fn lunar_cycle_days(&self) -> u8 {
        self.lunar_cycle_days
    }

    pub fn lunar(&self) -> LunarTuning {
        self.lunar.unwrap_or_default()
    }

    pub(crate) fn invalid_field(
        &self,
        regions: &[RegionDefinition],
        requires_lunar: bool,
    ) -> Option<&'static str> {
        if self.algorithm_version != CLIMATE_ALGORITHM_VERSION || self.revision == 0 {
            return Some("climate.version");
        }
        if !(MIN_DAY_DURATION_MS..=MAX_DAY_DURATION_MS).contains(&self.day_duration_ms)
            || self.initial_phase_virtual_ms >= VIRTUAL_DAY_MS
            || !(1..=64).contains(&self.lunar_cycle_days)
        {
            return Some("climate.clock");
        }
        if !self.lunar.map_or(!requires_lunar, LunarTuning::valid) {
            return Some("climate.lunar");
        }
        if !self.valid_front() {
            return Some("climate.front");
        }
        if !self.valid_regions(regions) {
            return Some("climate.regions");
        }
        self.regions
            .iter()
            .any(|profile| !profile.valid())
            .then_some("climate.regional_profile")
    }

    fn valid_front(&self) -> bool {
        (60_000..=3_600_000).contains(&self.window_ms)
            && (1000..=self.window_ms / 2).contains(&self.transition_ms)
            && self.front_step != [0, 0]
            && self
                .front_step
                .into_iter()
                .all(|axis| (-1024..=1024).contains(&axis))
    }

    fn valid_regions(&self, regions: &[RegionDefinition]) -> bool {
        self.regions.len() == regions.len()
            && regions.iter().all(|region| {
                self.regions
                    .iter()
                    .filter(|profile| profile.region == region.key())
                    .count()
                    == 1
            })
            && self.regions.iter().enumerate().all(|(index, profile)| {
                self.regions[..index]
                    .iter()
                    .all(|earlier| profile.position != earlier.position)
            })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RegionalClimate {
    pub(super) region: String,
    pub(super) position: [i32; 2],
    pub(super) temperature_deci_celsius: i16,
    pub(super) diurnal_swing_deci_celsius: u16,
    pub(super) humidity_permille: u16,
    pub(super) morning_mist_permille: u16,
    pub(super) wind_speed_cm_s: u16,
    pub(super) prevailing_wind_turns: u16,
    /// Clear, cloudy, mist, rain, storm. Thresholds use the cumulative weights.
    pub(super) weights: [u8; 5],
}

impl RegionalClimate {
    fn valid(&self) -> bool {
        self.position
            .into_iter()
            .all(|axis| (-65_536..=65_536).contains(&axis))
            && (-600..=450).contains(&self.temperature_deci_celsius)
            && self.diurnal_swing_deci_celsius <= 150
            && self.humidity_permille <= 1000
            && self.morning_mist_permille <= 1000
            && self.wind_speed_cm_s <= 3000
            && self.weights.into_iter().map(u16::from).sum::<u16>() == 100
    }
}
