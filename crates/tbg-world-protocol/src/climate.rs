//! Bound the climate sample and weather extrapolation data carried by wire 1.21.

use serde::{Deserialize, Serialize};

use crate::{WireError, codec::require_nonzero};

/// Header plus the largest canonical ClimateSync payload (114 bytes).
pub const MAX_CLIMATE_FRAME: usize = crate::HEADER_LEN + 114;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ClimateSync {
    pub world_id: u64,
    pub region_id: u64,
    pub region_epoch: u64,
    pub revision: u64,
    /// Absolute virtual milliseconds at the sample instant, including the initial phase.
    pub virtual_time_ms: u64,
    /// Real milliseconds per virtual day.
    pub day_duration_ms: u32,
    /// Real milliseconds from the current weather endpoint to the sample instant.
    pub transition_elapsed_ms: u32,
    pub transition_duration_ms: u32,
    pub current: ClimateParameters,
    pub target: ClimateParameters,
    /// Public lunar calendar origin, with 65,536 steps per full turn.
    pub lunar_phase_offset_turns: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct ClimateParameters {
    pub temperature_deci_celsius: i16,
    pub humidity_permille: u16,
    pub cloud_cover_permille: u16,
    pub cloud_density_permille: u16,
    pub precipitation_permille: u16,
    pub fog_permille: u16,
    pub visibility_permille: u16,
    /// Clockwise bearing from positive Z, with 65,536 steps per turn.
    pub wind_direction_turns: u16,
    pub wind_speed_cm_s: u16,
    pub wind_gust_cm_s: u16,
    pub storm_permille: u16,
    pub surface_wetness_permille: u16,
}

impl ClimateSync {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[
            self.world_id,
            self.region_id,
            self.region_epoch,
            self.revision,
        ])?;
        if !(60_000..=604_800_000).contains(&self.day_duration_ms)
            || !(1..=600_000).contains(&self.transition_duration_ms)
            || self.transition_elapsed_ms > self.transition_duration_ms
            || !self.current.valid()
            || !self.target.valid()
        {
            return Err(WireError::InvalidClimate);
        }
        Ok(())
    }
}

impl ClimateParameters {
    fn valid(self) -> bool {
        (-800..=650).contains(&self.temperature_deci_celsius)
            && self.wind_speed_cm_s <= self.wind_gust_cm_s
            && self.wind_gust_cm_s <= 6_000
            && [
                self.humidity_permille,
                self.cloud_cover_permille,
                self.cloud_density_permille,
                self.precipitation_permille,
                self.fog_permille,
                self.visibility_permille,
                self.storm_permille,
                self.surface_wetness_permille,
            ]
            .into_iter()
            .all(|value| value <= 1_000)
    }
}
