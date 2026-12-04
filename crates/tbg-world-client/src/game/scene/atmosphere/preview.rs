//! Explicit native loopback-only overrides for renderer captures and development.

use std::net::SocketAddr;

use bevy::prelude::Resource;
use tbg_world_core::climate::{VIRTUAL_DAY_MS, WeatherState, WorldTime};

use super::{SkySample, profiles::TimeOfDay};

#[derive(Clone, Copy, Default, Resource)]
pub(super) struct Preview(Option<SkySample>);

impl Preview {
    pub(super) fn from_env(endpoint: &str) -> Self {
        if !loopback(endpoint) || std::env::var("TBG_CLIMATE_PREVIEW").as_deref() != Ok("1") {
            return Self::default();
        }
        let read = |name: &str| std::env::var(name).unwrap_or_default().to_ascii_lowercase();
        let at = read("TBG_TIME_OF_DAY");
        let hour = TimeOfDay::parse(&at).unwrap_or_default().preview_hour();
        let day = read("TBG_CLIMATE_PREVIEW_DAY").parse::<u32>().unwrap_or(0);
        let virtual_ms =
            u64::from(day) * VIRTUAL_DAY_MS + clock_time(&at).unwrap_or(hour * 3_600_000);
        Self(Some(SkySample {
            time: WorldTime::at(virtual_ms),
            weather: weather(&read("TBG_WEATHER")),
            lunar_phase_offset_turns: read("TBG_CLIMATE_PREVIEW_LUNAR_OFFSET_TURNS")
                .parse()
                .unwrap_or(0),
        }))
    }

    pub(super) fn sample(self) -> Option<SkySample> {
        self.0
    }
}

fn loopback(endpoint: &str) -> bool {
    endpoint
        .strip_prefix("ws://")
        .and_then(|endpoint| endpoint.strip_suffix("/ws"))
        .and_then(|authority| authority.parse::<SocketAddr>().ok())
        .is_some_and(|address| address.ip().is_loopback() && address.port() != 0)
}

fn clock_time(at: &str) -> Option<u64> {
    let (hour, minute) = at.split_once(':')?;
    let hour: u64 = hour.parse().ok()?;
    let minute: u64 = minute.parse().ok()?;
    (hour < 24 && minute < 60).then(|| hour * 3_600_000 + minute * 60_000)
}

fn weather(label: &str) -> Option<WeatherState> {
    let (cover, density, precipitation, fog, visibility, storm) = match label {
        "overcast" => (870, 820, 0, 160, 800, 0),
        "mist" => (360, 340, 0, 690, 360, 0),
        "rain" => (910, 870, 680, 460, 580, 0),
        "storm" => (970, 960, 930, 660, 380, 900),
        _ => return None,
    };
    Some(WeatherState {
        cloud_cover_permille: cover,
        cloud_density_permille: density,
        precipitation_permille: precipitation,
        fog_permille: fog,
        visibility_permille: visibility,
        wind_direction_turns: 24576,
        wind_speed_cm_s: 250 + storm,
        wind_gust_cm_s: 380 + storm,
        storm_permille: storm,
        surface_wetness_permille: precipitation,
        ..WeatherState::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_overrides_require_literal_loopback_and_valid_hours() {
        assert!(loopback("ws://127.0.0.1:1234/ws"));
        assert!(loopback("ws://[::1]:1234/ws"));
        assert!(!loopback("wss://127.0.0.1:1234/ws"));
        assert!(!loopback("ws://127.0.0.1:1234@example.org/ws"));
        assert_eq!(clock_time("23:45"), Some(85_500_000));
        assert_eq!(clock_time("24:00"), None);
    }
}
