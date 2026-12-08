//! Continuous weather shading and drift over the shared scene and sky material.

use std::f32::consts::TAU;

use bevy::prelude::*;
use tbg_world_core::climate::WeatherState;

use super::{celestial::smooth, profiles::Atmosphere};

const CUMULUS_LAYERS: [f32; 3] = [1.0, 2.9, 6.0];
const REFERENCE_WIND: Vec2 = Vec2::new(0.955, 0.297);
const CIRRUS_AXIS: Vec2 = REFERENCE_WIND;

pub(super) fn shade(mut air: Atmosphere, weather: WeatherState) -> Atmosphere {
    let cloud = unit(weather.cloud_cover_permille);
    let density = unit(weather.cloud_density_permille);
    let precipitation = unit(weather.precipitation_permille);
    let fog = unit(weather.fog_permille);
    let storm = unit(weather.storm_permille);
    let visibility = unit(weather.visibility_permille);
    let overcast = smooth(0.40, 1.0, cloud) * (0.60 + density * 0.40);
    let sun_attenuation = (1.0 - 0.57 * overcast - 0.18 * precipitation - 0.12 * storm).max(0.13);
    let grayscale = (0.42 * overcast + 0.17 * precipitation).min(0.64);
    let mute = |c: Vec3| c.lerp(Vec3::splat(c.dot(Vec3::new(0.25, 0.60, 0.15))), grayscale);

    air.cover = air.cover * 0.14 + cloud * 0.86;
    air.softness += 0.10 * density;
    air.cirrus *= 1.0 - 0.85 * overcast;
    air.sun_lux *= sun_attenuation;
    air.fog_sun.w *= sun_attenuation;
    air.ambient_lux *= 1.0 - 0.18 * overcast;
    air.skylight *= 1.0 - 0.28 * overcast;
    air.haze = mute(air.haze);
    air.zenith = mute(air.zenith).lerp(air.haze, overcast * 0.46);
    air.horizon = mute(air.horizon);
    air.cloud_lit = mute(air.cloud_lit) * (1.0 - 0.37 * overcast - 0.16 * storm);
    air.cloud_shade = mute(air.cloud_shade) * (1.0 - 0.40 * overcast - 0.18 * storm);
    air.fog *= Vec2::new(1.0 - 0.80 * fog, 0.33 + 0.67 * visibility);
    air.fog.x = air.fog.x.min(air.fog.y - 2.0);
    air.mist += 0.17 * fog;
    air.ridge_mist = (air.ridge_mist + fog * 0.3).min(1.0);
    air
}

#[derive(Default)]
pub(super) struct CloudDrift([Vec2; 4]);

impl CloudDrift {
    pub(super) fn advance(&mut self, weather: Option<WeatherState>, dt: f32) {
        let velocity = weather.map_or(REFERENCE_WIND * 0.0011, |state| {
            let bearing = f32::from(state.wind_direction_turns) * (TAU / 65_536.0);
            let (east, north) = bearing.sin_cos();
            let meters_per_second = f32::from(state.wind_speed_cm_s) * 0.01;
            Vec2::new(east, north) * (0.00042 * meters_per_second)
        });
        for (offset, scale) in self.0.iter_mut().zip(CUMULUS_LAYERS) {
            drift(offset, velocity * (dt * scale));
        }
        // This basis and scale match the stretched cirrus projection in sky.wesl.
        let across = Vec2::new(-CIRRUS_AXIS.y, CIRRUS_AXIS.x);
        let cirrus = Vec2::new(velocity.dot(CIRRUS_AXIS), velocity.dot(across));
        drift(
            &mut self.0[3],
            cirrus * Vec2::new(0.09, 0.55) * (1.7 / 0.42 * dt),
        );
    }

    pub(super) fn packed(&self) -> [Vec4; 2] {
        let join = |a: Vec2, b: Vec2| Vec4::new(a.x, a.y, b.x, b.y);
        [join(self.0[0], self.0[1]), join(self.0[2], self.0[3])]
    }
}

fn drift(offset: &mut Vec2, displacement: Vec2) {
    let step = *offset - displacement;
    // A common wrap before fractional scaling would make the layers jump.
    *offset = Vec2::new(step.x.rem_euclid(1.0), step.y.rem_euclid(1.0));
}

fn unit(permille: u16) -> f32 {
    f32::from(permille) * 0.001
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_motion_retains_positions_when_wind_turns() {
        let mut drift = CloudDrift::default();
        drift.advance(None, 1.0);
        let initial = drift.packed();
        let wind = WeatherState {
            wind_speed_cm_s: 1_500,
            wind_direction_turns: 48_000,
            ..WeatherState::default()
        };
        drift.advance(Some(wind), 0.0);
        assert_eq!(drift.packed(), initial);
        drift.advance(Some(wind), 0.01);
        for (before, after) in initial.into_iter().zip(drift.packed()) {
            for (a, b) in before.to_array().into_iter().zip(after.to_array()) {
                let difference = (a - b).abs();
                assert!(difference.min(1.0 - difference) < 0.001);
            }
        }
    }

    #[test]
    fn extreme_visibility_keeps_fog_limits_ordered() {
        let air = super::super::profiles::region(
            "ancient-highlands",
            tbg_world_core::content::RegionBiome::Frontier,
        );
        let shown = shade(air, WeatherState::default());
        assert!(shown.fog.y - shown.fog.x >= 2.0);
    }
}
