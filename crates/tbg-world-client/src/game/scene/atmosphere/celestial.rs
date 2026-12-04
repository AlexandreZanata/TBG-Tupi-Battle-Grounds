//! Continuous solar and lunar orbits and scene lighting from the sampled world clock.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use tbg_world_core::climate::WorldTime;

const DEFAULT_LUNAR_DAYS: u8 = 8;
const SKY_LATITUDE_RADIANS: f32 = -0.31;

#[derive(Clone, Copy)]
pub(super) struct Celestial {
    pub(super) sun: Vec3,
    pub(super) moon: Vec3,
    pub(super) daybreak: f32,
    pub(super) moon_visibility: f32,
    pub(super) sun_strength: f32,
    pub(super) moon_strength: f32,
}

impl Celestial {
    pub(super) fn at(time: WorldTime, lunar_days: Option<u8>) -> Self {
        let angle = hour(time) * (TAU / 24.0) - PI;
        let phase = f32::from(time.lunar_phase(lunar_days.unwrap_or(DEFAULT_LUNAR_DAYS)))
            * (TAU / 65_536.0);
        let sun = orbit(angle);
        let moon = orbit(angle + phase);
        let daybreak = smooth(-0.18, 0.13, sun.y);
        let moon_visibility = smooth(-0.03, 0.05, moon.y) * (1.0 - 0.82 * daybreak);
        Self {
            sun,
            moon,
            daybreak,
            moon_visibility,
            sun_strength: smooth(-0.018, 0.23, sun.y),
            moon_strength: smooth(0.01, 0.20, moon.y)
                * smooth(0.08, 0.27, -sun.y)
                * (0.5 - 0.5 * phase.cos()),
        }
    }

    pub(super) fn solar_light(self) -> bool {
        self.sun.y >= -0.05
    }
}

pub(super) fn hour(time: WorldTime) -> f32 {
    time.ms_of_day as f32 / 3_600_000.0
}

pub(super) fn smooth(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn orbit(angle: f32) -> Vec3 {
    let (east, meridian) = angle.sin_cos();
    let (latitude_sin, latitude_cos) = SKY_LATITUDE_RADIANS.sin_cos();
    Vec3::new(-east, meridian * latitude_cos, -meridian * latitude_sin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::climate::VIRTUAL_DAY_MS;

    #[test]
    fn orbit_rises_east_sets_west_and_crosses_midnight_continuously() {
        let sun_at = |time| Celestial::at(WorldTime::at(time), Some(8)).sun;
        assert!(sun_at(6 * 3_600_000).x > 0.99);
        assert!(sun_at(18 * 3_600_000).x < -0.99);
        assert!(sun_at(12 * 3_600_000).y > 0.9);
        assert!(sun_at(VIRTUAL_DAY_MS - 1).distance(sun_at(VIRTUAL_DAY_MS + 1)) < 0.0001);
    }

    #[test]
    fn full_moon_fills_midnight_and_new_moon_has_no_direct_light() {
        let new = Celestial::at(WorldTime::at(0), Some(8));
        let full = Celestial::at(WorldTime::at(4 * VIRTUAL_DAY_MS), Some(8));
        assert_eq!(new.moon_strength, 0.0);
        assert!(full.moon.y > 0.9 && full.moon_strength > 0.9);
        assert!(!full.solar_light() && full.sun_strength == 0.0);
    }
}
