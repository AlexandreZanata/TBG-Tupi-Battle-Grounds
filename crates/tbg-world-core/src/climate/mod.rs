//! Pure persistent clock projections and regional Living Skies weather.

mod circadian;
mod clock;
mod config;
mod field;
mod lunar;
mod seed;
mod weather;

pub use circadian::CircadianState;
pub use clock::{ClockAnchor, MAX_DAY_DURATION_MS, MIN_DAY_DURATION_MS, VIRTUAL_DAY_MS, WorldTime};
pub use config::{CLIMATE_ALGORITHM_VERSION, ClimateConfig};
pub use lunar::{LunarPhase, LunarTuning, lunar_phase_offset_turns};
pub use seed::{ClimateDomain, derive_seed};
pub use weather::{
    MAX_TEMPERATURE_DECI_CELSIUS, MAX_WIND_SPEED_CM_S, MIN_TEMPERATURE_DECI_CELSIUS,
    WeatherCondition, WeatherState,
};

/// Ease a fixed-point transition across [0, 1000], including both endpoints.
pub fn smooth_weight(elapsed_ms: u64, duration_ms: u64) -> u16 {
    if elapsed_ms >= duration_ms {
        return 1000;
    }
    let phase = (u128::from(elapsed_ms) * 1000 / u128::from(duration_ms)) as u32;
    (phase * phase * (3000 - 2 * phase) / 1_000_000) as u16
}

fn lerp(a: i32, b: i32, weight: u16) -> i32 {
    (a * i32::from(1000 - weight) + b * i32::from(weight)) / 1000
}

#[cfg(test)]
mod tests;
