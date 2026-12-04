//! Epoch-scoped weather forecasts and the world clock projected into the game frame.

use std::time::Duration;

use tbg_world_core::climate::{WeatherState, smooth_weight};
use tbg_world_protocol::{ClimateParameters, ClimateSync, RegionBegin};

use super::climate_clock::ClimateClock;

const WEATHER_CORRECTION_MS: u64 = 750;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) struct ClimateFrame {
    pub(in crate::game) virtual_time_ms: u64,
    pub(in crate::game) lunar_phase_offset_turns: u16,
    pub(in crate::game) weather: Option<WeatherState>,
}

#[derive(Default)]
pub(super) struct ClientClimate {
    world_id: Option<u64>,
    clock: Option<ClimateClock>,
    forecast: Option<Forecast>,
    lunar_phase_offset_turns: u16,
}

impl ClientClimate {
    pub(super) fn enter_world(&mut self, world_id: u64) {
        *self = Self {
            world_id: Some(world_id),
            ..Self::default()
        };
    }

    pub(super) fn change_region(&mut self) {
        self.forecast = None;
    }

    pub(super) fn receive(
        &mut self,
        region: Option<&RegionBegin>,
        sync: ClimateSync,
        now: Duration,
    ) {
        if self.world_id != Some(sync.world_id)
            || (self.clock.is_some()
                && self.lunar_phase_offset_turns != sync.lunar_phase_offset_turns)
            || !region.is_some_and(|region| {
                region.region_id == sync.region_id && region.region_epoch == sync.region_epoch
            })
            || self
                .forecast
                .is_some_and(|last| last.revision >= sync.revision)
        {
            return;
        }
        self.clock = Some(ClimateClock::observe(
            self.clock,
            sync.virtual_time_ms,
            sync.day_duration_ms,
            now,
        ));
        self.lunar_phase_offset_turns = sync.lunar_phase_offset_turns;
        self.forecast = Some(Forecast {
            revision: sync.revision,
            received: now,
            elapsed_ms: u64::from(sync.transition_elapsed_ms),
            duration_ms: u64::from(sync.transition_duration_ms),
            current: weather_state(sync.current),
            target: weather_state(sync.target),
            previous: self.forecast.map(|forecast| forecast.sample(now)),
        });
    }

    pub(super) fn sample(&self, now: Duration) -> Option<ClimateFrame> {
        Some(ClimateFrame {
            virtual_time_ms: self.clock?.sample(now),
            lunar_phase_offset_turns: self.lunar_phase_offset_turns,
            weather: self.forecast.map(|forecast| forecast.sample(now)),
        })
    }
}

#[derive(Clone, Copy)]
struct Forecast {
    revision: u64,
    received: Duration,
    elapsed_ms: u64,
    duration_ms: u64,
    current: WeatherState,
    target: WeatherState,
    previous: Option<WeatherState>,
}

impl Forecast {
    fn sample(self, now: Duration) -> WeatherState {
        let since_receipt_ms =
            u64::try_from(now.saturating_sub(self.received).as_millis()).unwrap_or(u64::MAX);
        let within_forecast_ms = self.elapsed_ms.saturating_add(since_receipt_ms);
        let weight = if within_forecast_ms >= self.duration_ms {
            1_000
        } else {
            (1_000 * within_forecast_ms / self.duration_ms) as u16
        };
        let weather = self.current.interpolate(self.target, weight);
        // Forecasts are rolling samples of already-eased authoritative weather.
        // Smooth only replacement error, leaving the forecast itself linear.
        self.previous.map_or(weather, |previous| {
            previous.interpolate(
                weather,
                smooth_weight(since_receipt_ms, WEATHER_CORRECTION_MS),
            )
        })
    }
}

fn weather_state(wire: ClimateParameters) -> WeatherState {
    WeatherState {
        temperature_deci_celsius: wire.temperature_deci_celsius,
        humidity_permille: wire.humidity_permille,
        cloud_cover_permille: wire.cloud_cover_permille,
        cloud_density_permille: wire.cloud_density_permille,
        precipitation_permille: wire.precipitation_permille,
        fog_permille: wire.fog_permille,
        visibility_permille: wire.visibility_permille,
        wind_direction_turns: wire.wind_direction_turns,
        wind_speed_cm_s: wire.wind_speed_cm_s,
        wind_gust_cm_s: wire.wind_gust_cm_s,
        storm_permille: wire.storm_permille,
        surface_wetness_permille: wire.surface_wetness_permille,
    }
}
