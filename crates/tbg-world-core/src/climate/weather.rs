//! Regional weather composition and fixed-point snapshots for the environment.

use serde::{Deserialize, Serialize};

use super::config::RegionalClimate;
use super::{ClimateConfig, ClimateDomain, WorldTime, derive_seed, lerp, smooth_weight};

pub const MIN_TEMPERATURE_DECI_CELSIUS: i16 = -800;
pub const MAX_TEMPERATURE_DECI_CELSIUS: i16 = 650;
pub const MAX_WIND_SPEED_CM_S: u16 = 6000;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct WeatherState {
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

impl WeatherState {
    pub fn valid(&self) -> bool {
        (MIN_TEMPERATURE_DECI_CELSIUS..=MAX_TEMPERATURE_DECI_CELSIUS)
            .contains(&self.temperature_deci_celsius)
            && self.wind_speed_cm_s <= self.wind_gust_cm_s
            && self.wind_gust_cm_s <= MAX_WIND_SPEED_CM_S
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
            .all(|value| value <= 1000)
    }

    /// Linear interpolation between sampled states, with the shortest angular wind path.
    pub fn interpolate(self, other: Self, weight_permille: u16) -> Self {
        let weight = weight_permille.min(1000);
        let blend = |a, b| lerp(i32::from(a), i32::from(b), weight) as u16;
        let delta = i32::from(
            other
                .wind_direction_turns
                .wrapping_sub(self.wind_direction_turns) as i16,
        );
        Self {
            temperature_deci_celsius: lerp(
                i32::from(self.temperature_deci_celsius),
                i32::from(other.temperature_deci_celsius),
                weight,
            ) as i16,
            humidity_permille: blend(self.humidity_permille, other.humidity_permille),
            cloud_cover_permille: blend(self.cloud_cover_permille, other.cloud_cover_permille),
            cloud_density_permille: blend(
                self.cloud_density_permille,
                other.cloud_density_permille,
            ),
            precipitation_permille: blend(
                self.precipitation_permille,
                other.precipitation_permille,
            ),
            fog_permille: blend(self.fog_permille, other.fog_permille),
            visibility_permille: blend(self.visibility_permille, other.visibility_permille),
            wind_direction_turns: self
                .wind_direction_turns
                .wrapping_add((delta * i32::from(weight) / 1000) as u16),
            wind_speed_cm_s: blend(self.wind_speed_cm_s, other.wind_speed_cm_s),
            wind_gust_cm_s: blend(self.wind_gust_cm_s, other.wind_gust_cm_s),
            storm_permille: blend(self.storm_permille, other.storm_permille),
            surface_wetness_permille: blend(
                self.surface_wetness_permille,
                other.surface_wetness_permille,
            ),
        }
    }

    pub fn is_windy(self) -> bool {
        self.wind_speed_cm_s >= 850
    }

    /// A single display label. Fog, wind and wet surfaces may coexist with rain.
    pub fn condition(self, time: WorldTime) -> WeatherCondition {
        use WeatherCondition::*;
        if let Some(precipitation) = self.rain_condition() {
            return precipitation;
        }
        match self {
            state if state.fog_permille >= 550 => DenseFog,
            state if state.fog_permille >= 240 && time.morning_mist() >= 400 => MorningMist,
            state if state.surface_wetness_permille >= 410 => PostRain,
            state if state.cloud_cover_permille >= 850 => Overcast,
            state if state.cloud_cover_permille >= 600 => Cloudy,
            state if state.cloud_cover_permille >= 300 => PartlyCloudy,
            state if state.is_windy() => Windy,
            _ => Clear,
        }
    }

    fn rain_condition(self) -> Option<WeatherCondition> {
        use WeatherCondition::*;
        Some(match self {
            state if state.storm_permille >= 550 => Thunderstorm,
            state if state.precipitation_permille >= 760 => HeavyRain,
            state if state.precipitation_permille >= 410 => ModerateRain,
            state if state.precipitation_permille >= 70 => LightRain,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeatherCondition {
    Clear,
    PartlyCloudy,
    Cloudy,
    Overcast,
    MorningMist,
    DenseFog,
    LightRain,
    ModerateRain,
    HeavyRain,
    Thunderstorm,
    Windy,
    PostRain,
}

impl ClimateConfig {
    /// Sample a directly addressable weather window on the immutable real timeline.
    pub fn sample(
        &self,
        seed: u64,
        region_key: &str,
        real_elapsed_ms: u64,
        virtual_ms: u64,
    ) -> Option<WeatherState> {
        let profile = self
            .regions
            .iter()
            .find(|profile| profile.region == region_key)?;
        let world_seed = derive_seed(seed, ClimateDomain::WorldClimate, 0);
        let fronts = derive_seed(world_seed, ClimateDomain::WeatherFronts, 0);
        let winds = derive_seed(world_seed, ClimateDomain::WeatherFronts, 1);
        let lead_ms = self.transition_ms / 2;
        let pressure = self.front(fronts, profile.position, real_elapsed_ms);
        let incoming = self.front(
            fronts,
            profile.position,
            real_elapsed_ms.saturating_add(lead_ms),
        );
        let recent = self.front(
            fronts,
            profile.position,
            real_elapsed_ms.saturating_sub(self.transition_ms * 2),
        );
        let wind = self.front(winds, profile.position, real_elapsed_ms);
        Some(profile.compose(WorldTime::at(virtual_ms), pressure, incoming, recent, wind))
    }
}

impl RegionalClimate {
    fn compose(
        &self,
        time: WorldTime,
        pressure: i32,
        incoming: i32,
        recent: i32,
        wind: i32,
    ) -> WeatherState {
        let [clear, cloudy, mist, _, storm] = self.weights.map(|weight| i32::from(weight) * 10);
        let rain_start = clear + cloudy + mist;
        let storm_start = 1000 - storm;
        let rain_at = |rank| {
            ramp(
                rank,
                rain_start,
                (storm_start + storm / 2).max(rain_start + 1),
            )
        };
        let rain = rain_at(pressure);
        let cloud = ramp(
            pressure.max(incoming),
            clear.saturating_sub(170),
            rain_start + 50,
        );
        let fog = i32::from(self.morning_mist_permille) * i32::from(time.morning_mist()) / 1000
            + ramp(
                pressure,
                clear + cloudy / 2,
                rain_start.max(clear + cloudy / 2 + 1),
            ) * 330
                / 1000;
        let storm = if storm > 0 {
            ramp(pressure, storm_start, 1000)
        } else {
            0
        };
        let wind_speed = i32::from(self.wind_speed_cm_s) + wind / 2 + storm * 2;
        let temperature = self.temperature_at(time, cloud, rain);
        WeatherState {
            temperature_deci_celsius: temperature,
            humidity_permille: permille(i32::from(self.humidity_permille) + pressure / 2 - 160),
            cloud_cover_permille: permille(70 + cloud),
            cloud_density_permille: permille(100 + cloud * 3 / 5 + storm / 3),
            precipitation_permille: permille(rain),
            fog_permille: permille(fog),
            visibility_permille: permille(1000 - fog.min(1000) * 3 / 4 - rain / 5),
            wind_direction_turns: self
                .prevailing_wind_turns
                .wrapping_add(((wind - 500) * 28) as u16),
            wind_speed_cm_s: wind_speed.min(i32::from(MAX_WIND_SPEED_CM_S)) as u16,
            wind_gust_cm_s: (wind_speed + 50 + wind / 3 + storm / 2)
                .min(i32::from(MAX_WIND_SPEED_CM_S)) as u16,
            storm_permille: permille(storm),
            surface_wetness_permille: permille((rain * 3 / 4).max(rain_at(recent) * 9 / 10)),
        }
    }

    fn temperature_at(&self, time: WorldTime, cloud: i32, rain: i32) -> i16 {
        let sun = i32::from(time.circadian().daylight_permille);
        let temp = i32::from(self.temperature_deci_celsius)
            + i32::from(self.diurnal_swing_deci_celsius) * (sun * 2 - 1000) / 1000
            - cloud / 80
            - rain / 25;
        temp.clamp(
            i32::from(MIN_TEMPERATURE_DECI_CELSIUS),
            i32::from(MAX_TEMPERATURE_DECI_CELSIUS),
        ) as i16
    }
}

fn ramp(value: i32, start: i32, end: i32) -> i32 {
    i32::from(smooth_weight(
        value.saturating_sub(start).max(0) as u64,
        (end - start) as u64,
    ))
}

fn permille(value: i32) -> u16 {
    value.clamp(0, 1000) as u16
}
