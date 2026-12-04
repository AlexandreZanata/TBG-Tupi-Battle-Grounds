//! Share the transmitted celestial light and select the single scene shadow caster.

use bevy::prelude::*;
use tbg_world_core::climate::LunarTuning;

use super::{celestial::Celestial, profiles::Atmosphere};

#[derive(Resource, Clone, Copy, PartialEq)]
pub(in crate::game) struct CelestialLight {
    pub sun_direction: Vec3,
    pub sun_strength: f32,
    pub moon_direction: Vec3,
    pub moon_strength: f32,
    pub moon_illuminance: f32,
    /// Linear RGB shared by the direct light and analytic water reflection.
    pub moon_color: Vec3,
}

impl Default for CelestialLight {
    fn default() -> Self {
        Self {
            sun_direction: Vec3::Y,
            sun_strength: 1.0,
            moon_direction: Vec3::NEG_Y,
            moon_strength: 0.0,
            moon_illuminance: 0.0,
            moon_color: Vec3::ONE,
        }
    }
}

impl CelestialLight {
    pub(super) fn sample(
        celestial: Celestial,
        daylight_lux: f32,
        air: &Atmosphere,
        tuning: LunarTuning,
    ) -> Self {
        let tint = celestial.moon_tint;
        let color = Color::srgb(tint.x, tint.y, tint.z).to_linear();
        Self {
            sun_direction: celestial.sun,
            sun_strength: (air.sun_lux / daylight_lux * celestial.sun_strength).clamp(0.0, 1.0),
            moon_direction: celestial.moon,
            moon_strength: celestial.moon_strength,
            moon_illuminance: f32::from(tuning.max_illuminance_lux) * celestial.moon_strength,
            moon_color: Vec3::new(color.red, color.green, color.blue),
        }
    }

    pub(super) fn key(
        self,
        celestial: Celestial,
        air: &Atmosphere,
        tuning: LunarTuning,
    ) -> KeyLight {
        if celestial.solar_key() {
            let sun = air.sun;
            let illuminance = air.sun_lux * celestial.sun_strength;
            let fog = air.fog_sun;
            KeyLight {
                direction: self.sun_direction,
                up: Vec3::Y,
                color: Color::srgb(sun.x, sun.y, sun.z),
                illuminance,
                fog_color: Color::srgba(fog.x, fog.y, fog.z, fog.w * celestial.sun_strength),
                shadows: illuminance >= 50.0,
            }
        } else {
            let tint = celestial.moon_tint;
            let rgb = self.moon_color;
            KeyLight {
                direction: self.moon_direction,
                up: self.moon_direction.cross(celestial.moon_right),
                color: Color::linear_rgb(rgb.x, rgb.y, rgb.z),
                illuminance: self.moon_illuminance,
                fog_color: Color::srgba(tint.x, tint.y, tint.z, 0.24 * self.moon_strength),
                shadows: self.moon_illuminance > 0.0
                    && self.moon_illuminance >= f32::from(tuning.shadow_min_illuminance_lux),
            }
        }
    }
}

pub(super) struct KeyLight {
    pub(super) direction: Vec3,
    pub(super) up: Vec3,
    pub(super) color: Color,
    pub(super) illuminance: f32,
    pub(super) fog_color: Color,
    pub(super) shadows: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::scene::atmosphere::profiles;
    use tbg_world_core::climate::WorldTime;

    #[test]
    fn c029_i06_shadow_key_follows_the_visible_moon_and_drops_below_the_threshold() {
        let air = profiles::region("outer-forest");
        let tuning = LunarTuning::default();
        let full = Celestial::at(WorldTime::at(0), 32_768, 0.31, None);
        let light = CelestialLight::sample(full, air.sun_lux, &air, tuning);
        let key = light.key(full, &air, tuning);
        assert!(key.shadows && key.illuminance > 0.0);
        assert_eq!(key.direction, full.moon);
        assert!(key.direction.y > 0.999 && key.direction.cross(key.up).length() > 0.999);
        assert_eq!(light.moon_illuminance, key.illuminance);

        let dim = Celestial::at(WorldTime::at(0), 8_192, 0.0, None);
        let light = CelestialLight::sample(dim, air.sun_lux, &air, tuning);
        let key = light.key(dim, &air, tuning);
        assert!(!key.shadows);
    }
}
