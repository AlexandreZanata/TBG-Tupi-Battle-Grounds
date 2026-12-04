//! Sample one authoritative forecast per region outside combat and publish bounded copies.

use std::{collections::BTreeMap, time::Duration};

use tbg_world_core::{
    ControlLease, RegionId, WorldState,
    climate::{ClimateConfig, ClockAnchor, WeatherState, WorldTime, lunar_phase_offset_turns},
};
use tbg_world_protocol::{ClimateParameters, ClimateSync};
use tokio::time::Instant;

use crate::persistence::climate::ClimateRecord;

use super::Owner;

const EVALUATION_INTERVAL: Duration = Duration::from_secs(10);
const BROADCAST_INTERVAL: Duration = Duration::from_secs(30);
const FORECAST_MS: u32 = 35_000;

#[derive(Clone, Copy)]
struct ClimateClock {
    anchor: ClockAnchor,
    utc_at_start_ms: i64,
    started: Instant,
    lunar_phase_offset_turns: u16,
}

impl ClimateClock {
    fn now(self, at: Instant) -> i64 {
        let elapsed = i64::try_from(at.saturating_duration_since(self.started).as_millis())
            .unwrap_or(i64::MAX);
        self.utc_at_start_ms.saturating_add(elapsed)
    }
}

#[derive(Clone, Copy)]
struct Forecast {
    started: Instant,
    current: WeatherState,
    target: WeatherState,
}

struct RegionClimate {
    key: String,
    forecast: Forecast,
    changed: bool,
}

/// The replaceable notification keeps the monotonic clock live until the driver sends.
#[derive(Clone, Copy)]
pub(crate) struct ClimateNotice {
    pub region_epoch: u64,
    pub revision: u64,
    world_id: u64,
    region_id: u64,
    clock: ClimateClock,
    forecast: Forecast,
}

impl ClimateNotice {
    pub(crate) fn packet(self, now: Instant) -> ClimateSync {
        let transition_elapsed_ms = now
            .saturating_duration_since(self.forecast.started)
            .as_millis()
            .min(u128::from(FORECAST_MS)) as u32;
        ClimateSync {
            world_id: self.world_id,
            region_id: self.region_id,
            region_epoch: self.region_epoch,
            revision: self.revision,
            virtual_time_ms: self.clock.anchor.virtual_at(self.clock.now(now)),
            day_duration_ms: self.clock.anchor.day_duration_ms() as u32,
            transition_elapsed_ms,
            transition_duration_ms: FORECAST_MS,
            current: parameters(self.forecast.current),
            target: parameters(self.forecast.target),
            lunar_phase_offset_turns: self.clock.lunar_phase_offset_turns,
        }
    }
}

pub(super) struct ClimateRuntime {
    world: ClimateRecord,
    clock: ClimateClock,
    regions: BTreeMap<RegionId, RegionClimate>,
    next_evaluation: Instant,
    next_broadcast: Instant,
}

impl ClimateRuntime {
    pub(super) fn new(
        record: ClimateRecord,
        config: &ClimateConfig,
        world: &WorldState,
        now: Instant,
        utc_now_ms: i64,
    ) -> Option<Self> {
        let clock = ClimateClock {
            anchor: record.clock,
            utc_at_start_ms: utc_now_ms.max(record.clock.epoch_utc_ms()),
            started: now,
            lunar_phase_offset_turns: lunar_phase_offset_turns(record.seed, record.world),
        };
        let regions = world
            .regions()
            .map(|region| {
                let key = region.definition().key();
                Some((
                    region.id(),
                    RegionClimate {
                        key: key.to_owned(),
                        forecast: forecast(record, clock, config, key, now)?,
                        changed: false,
                    },
                ))
            })
            .collect::<Option<_>>()?;
        Some(Self {
            world: record,
            clock,
            regions,
            next_evaluation: now + EVALUATION_INTERVAL,
            next_broadcast: now + BROADCAST_INTERVAL,
        })
    }

    pub(super) fn utc_at(&self, now: Instant) -> i64 {
        self.clock.now(now)
    }

    pub(super) fn restore_floor(
        &mut self,
        floor_utc_ms: i64,
        now: Instant,
        config: &ClimateConfig,
    ) {
        if self.utc_at(now) < floor_utc_ms {
            self.clock.started = now;
            self.clock.utc_at_start_ms = floor_utc_ms;
            for region in self.regions.values_mut() {
                if let Some(sample) = forecast(self.world, self.clock, config, &region.key, now) {
                    region.forecast = sample;
                }
            }
        }
    }

    pub(super) fn notice(
        &self,
        lease: ControlLease,
        region_epoch: u64,
        revision: u64,
    ) -> Option<ClimateNotice> {
        let world = lease.binding().world();
        if world != self.world.world {
            return None;
        }
        let region = lease.entity().region;
        Some(ClimateNotice {
            world_id: world.get(),
            region_id: region.get(),
            region_epoch,
            revision,
            clock: self.clock,
            forecast: self.regions.get(&region)?.forecast,
        })
    }

    fn refresh(&mut self, config: &ClimateConfig, now: Instant) -> bool {
        self.next_evaluation = now + EVALUATION_INTERVAL;
        let periodic = now >= self.next_broadcast;
        if periodic {
            self.next_broadcast = now + BROADCAST_INTERVAL;
        }
        let mut publish = false;
        for region in self.regions.values_mut() {
            region.changed = false;
            let Some(sample) = forecast(self.world, self.clock, config, &region.key, now) else {
                continue;
            };
            region.changed =
                periodic || condition(self.clock, sample) != condition(self.clock, region.forecast);
            if region.changed {
                publish = true;
                // A late join uses the same interval already sent to this region.
                region.forecast = sample;
            }
        }
        publish
    }
}

impl Owner {
    pub(super) fn update_climate(&mut self, now: Instant) {
        let (Some(climate), Some(config)) = (&mut self.climate, self.catalog.climate()) else {
            return;
        };
        if now < climate.next_evaluation {
            return;
        }
        let start = Instant::now();
        let publish = climate.refresh(config, now);
        self.health.climate_evaluation.record(start.elapsed());
        if !publish {
            return;
        }
        for resident in self.residents.values_mut() {
            if climate
                .regions
                .get(&resident.handle.region)
                .is_some_and(|region| region.changed)
                && let Some(session) = resident.session.as_mut()
            {
                session.publish_climate(Some(climate));
            }
        }
    }
}

fn forecast(
    record: ClimateRecord,
    clock: ClimateClock,
    config: &ClimateConfig,
    key: &str,
    now: Instant,
) -> Option<Forecast> {
    let sample = |at| {
        let utc = clock.now(at);
        let real_elapsed_ms = utc.saturating_sub(record.world_epoch_utc_ms).max(0) as u64;
        config.sample(
            record.seed,
            key,
            real_elapsed_ms,
            clock.anchor.virtual_at(utc),
        )
    };
    Some(Forecast {
        started: now,
        current: sample(now)?,
        target: sample(now + Duration::from_millis(u64::from(FORECAST_MS)))?,
    })
}

fn condition(clock: ClimateClock, forecast: Forecast) -> tbg_world_core::climate::WeatherCondition {
    let time = WorldTime::at(clock.anchor.virtual_at(clock.now(forecast.started)));
    forecast.current.condition(time)
}

fn parameters(value: WeatherState) -> ClimateParameters {
    let WeatherState {
        temperature_deci_celsius,
        humidity_permille,
        cloud_cover_permille,
        cloud_density_permille,
        precipitation_permille,
        fog_permille,
        visibility_permille,
        wind_direction_turns,
        wind_speed_cm_s,
        wind_gust_cm_s,
        storm_permille,
        surface_wetness_permille,
    } = value;
    ClimateParameters {
        temperature_deci_celsius,
        humidity_permille,
        cloud_cover_permille,
        cloud_density_permille,
        precipitation_permille,
        fog_permille,
        visibility_permille,
        wind_direction_turns,
        wind_speed_cm_s,
        wind_gust_cm_s,
        storm_permille,
        surface_wetness_permille,
    }
}

#[cfg(test)]
mod tests;
