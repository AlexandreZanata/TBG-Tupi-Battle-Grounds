//! Continuous solar and lunar directions and transmitted light from the world clock.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use tbg_world_core::climate::{WeatherState, WorldTime};

const SKY_LATITUDE_RADIANS: f32 = -0.31;

#[derive(Clone, Copy)]
pub(super) struct Celestial {
    pub(super) sun: Vec3,
    pub(super) moon: Vec3,
    pub(super) moon_right: Vec3,
    pub(super) moon_tint: Vec3,
    pub(super) illuminated_fraction: f32,
    pub(super) daybreak: f32,
    pub(super) moon_visibility: f32,
    pub(super) sun_strength: f32,
    pub(super) moon_strength: f32,
}

impl Celestial {
    pub(super) fn at(
        time: WorldTime,
        phase_turns: u16,
        inclination_radians: f32,
        weather: Option<WeatherState>,
    ) -> Self {
        let angle = hour(time) * (TAU / 24.0) - PI;
        let phase = f32::from(phase_turns) * (TAU / 65_536.0);
        let sun = orbit(angle, SKY_LATITUDE_RADIANS);
        // The phase offsets the Moon eastward, so its daily transit follows the Sun later.
        let moon_angle = angle - phase;
        let moon_latitude = SKY_LATITUDE_RADIANS + inclination_radians;
        let moon = orbit(moon_angle, moon_latitude);
        // An orbital tangent keeps the texture orientation defined at the zenith.
        let moon_right = orbit(moon_angle + FRAC_PI_2, moon_latitude);
        let illuminated_fraction = (1.0 - phase.cos()) * 0.5;
        let daybreak = smooth(-0.18, 0.13, sun.y);
        let horizon = smooth(0.0, 0.28, moon.y);
        let elevation_transmission = 0.48 + 0.52 * moon.y.max(0.0).sqrt();
        let night = smooth(0.06, 0.25, -sun.y);
        let moon_strength = illuminated_fraction.powf(1.65)
            * horizon
            * elevation_transmission
            * moon_weather_transmission(weather)
            * night;
        let moon_tint =
            Vec3::new(1.0, 0.80, 0.62).lerp(Vec3::new(0.73, 0.83, 1.0), smooth(0.02, 0.37, moon.y));
        Self {
            sun,
            moon,
            moon_right,
            moon_tint,
            illuminated_fraction,
            daybreak,
            moon_visibility: smooth(-0.012, 0.075, moon.y) * (1.0 - 0.72 * daybreak),
            sun_strength: smooth(-0.018, 0.23, sun.y),
            moon_strength,
        }
    }

    pub(super) fn solar_key(self) -> bool {
        // Both directional contributions are zero at this handoff. Sky and indirect
        // light remain continuous while the single shadow caster changes direction.
        self.sun.y >= -0.04
    }
}

fn moon_weather_transmission(weather: Option<WeatherState>) -> f32 {
    let Some(weather) = weather else { return 1.0 };
    let unit = |permille: u16| f32::from(permille) * 0.001;
    let cloud_load =
        unit(weather.cloud_cover_permille) * (0.30 + 0.70 * unit(weather.cloud_density_permille));
    let cloud_transmission = 1.0 - 0.94 * cloud_load;
    let atmosphere_transmission =
        (1.0 - 0.64 * unit(weather.fog_permille) - 0.20 * unit(weather.precipitation_permille))
            .max(0.16);
    cloud_transmission * atmosphere_transmission
}

pub(super) fn hour(time: WorldTime) -> f32 {
    time.ms_of_day as f32 / 3_600_000.0
}

pub(super) fn smooth(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn orbit(angle: f32, latitude: f32) -> Vec3 {
    let (east, meridian) = angle.sin_cos();
    let (latitude_sin, latitude_cos) = latitude.sin_cos();
    Vec3::new(-east, meridian * latitude_cos, -meridian * latitude_sin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::climate::VIRTUAL_DAY_MS;

    const HOUR_MS: u64 = 3_600_000;
    const FULL: u16 = 32_768;

    fn clear(time: u64, offset: u16) -> Celestial {
        let time = WorldTime::at(time);
        Celestial::at(
            time,
            time.lunar_phase_with_offset(8, offset),
            5_f32.to_radians(),
            None,
        )
    }

    #[test]
    fn c029_i06_solar_orbit_crosses_midnight_continuously() {
        assert!(clear(6 * HOUR_MS, 0).sun.x > 0.99);
        assert!(clear(18 * HOUR_MS, 0).sun.x < -0.99);
        assert!(clear(12 * HOUR_MS, 0).sun.y > 0.9);
        let before = clear(8 * VIRTUAL_DAY_MS - 1, FULL);
        let after = clear(8 * VIRTUAL_DAY_MS + 1, FULL);
        assert!(before.sun.distance(after.sun) < 0.0001);
        assert!(before.moon.distance(after.moon) < 0.0002);
    }

    #[test]
    fn c029_i06_full_moon_transit_occurs_later_each_virtual_day() {
        let midnight = clear(0, FULL);
        let next_midnight = clear(VIRTUAL_DAY_MS, FULL);
        let delayed = clear(VIRTUAL_DAY_MS + 3 * HOUR_MS, FULL);
        assert!(midnight.moon.y > 0.9);
        assert!(next_midnight.moon.y < midnight.moon.y - 0.2);
        assert!(delayed.moon.y > midnight.moon.y - 0.01);
    }

    #[test]
    fn c029_i06_phases_control_direction_and_light_independently() {
        let new = clear(0, 0);
        let full = clear(0, FULL);
        assert!(new.sun.dot(new.moon) > 0.99);
        assert!(full.sun.dot(full.moon) < -0.99);
        assert_eq!(new.moon_strength, 0.0);
        assert!(full.moon_strength > 0.9);
        assert!(!full.solar_key() && full.sun_strength == 0.0);
        let noon = WorldTime::at(12 * HOUR_MS);
        let below_horizon = Celestial::at(noon, FULL, 0.0, None);
        assert!(below_horizon.moon.y < 0.0 && below_horizon.moon_strength == 0.0);
        let afternoon = Celestial::at(WorldTime::at(15 * HOUR_MS), 16_384, 0.0, None);
        assert!(afternoon.moon_visibility > 0.2 && afternoon.moon_strength == 0.0);
        let twilight = clear(18 * HOUR_MS + 11 * 60_000, FULL);
        assert!(!twilight.solar_key());
        assert_eq!(twilight.sun_strength, 0.0);
        assert_eq!(twilight.moon_strength, 0.0);
    }

    #[test]
    fn c029_i06_overcast_and_fog_attenuate_the_same_lunar_direction() {
        let time = WorldTime::at(0);
        let clear = Celestial::at(time, FULL, 0.0, None);
        let overcast = WeatherState {
            cloud_cover_permille: 1_000,
            cloud_density_permille: 900,
            ..WeatherState::default()
        };
        let fog = WeatherState {
            fog_permille: 900,
            ..overcast
        };
        let clouded = Celestial::at(time, FULL, 0.0, Some(overcast));
        let fogged = Celestial::at(time, FULL, 0.0, Some(fog));
        assert_eq!(clear.moon, clouded.moon);
        assert_eq!(clear.illuminated_fraction, fogged.illuminated_fraction);
        assert!(clouded.moon_strength < clear.moon_strength * 0.2);
        assert!(fogged.moon_strength < clouded.moon_strength * 0.5);
    }
}
