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
                shadow_on_lux: 50.0,
                shadow_off_lux: 40.0,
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
                shadow_on_lux: f32::from(tuning.shadow_min_illuminance_lux).max(f32::EPSILON),
                shadow_off_lux: (f32::from(tuning.shadow_min_illuminance_lux) * 0.8)
                    .max(f32::EPSILON),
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
    /// Illuminance that turns shadows on and the lower one that turns them off again: drifting
    /// cloud around a single threshold would otherwise flip the shadow map every frame.
    shadow_on_lux: f32,
    shadow_off_lux: f32,
}

impl KeyLight {
    pub(super) fn shadows(&self, previously_on: bool) -> bool {
        let threshold = if previously_on {
            self.shadow_off_lux
        } else {
            self.shadow_on_lux
        };
        self.illuminance > 0.0 && self.illuminance >= threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::scene::atmosphere::profiles;
    use tbg_world_core::climate::WorldTime;

    #[test]
    fn c029_i06_shadow_key_follows_the_visible_moon() {
        let air = profiles::region(
            "outer-forest",
            tbg_world_core::content::RegionBiome::Frontier,
        );
        let tuning = LunarTuning::default();
        let full = Celestial::at(WorldTime::at(0), 32_768, 0.31, None);
        let light = CelestialLight::sample(full, air.sun_lux, &air, tuning);
        let key = light.key(full, &air, tuning);
        assert!(key.shadows(false) && key.illuminance > 0.0);
        assert_eq!(key.direction, full.moon);
        assert!(key.direction.y > 0.999 && key.direction.cross(key.up).length() > 0.999);
        assert_eq!(light.moon_illuminance, key.illuminance);
    }

    #[test]
    fn c029_i06_no_moonlight_or_shadow_exists_below_the_horizon_or_under_the_threshold() {
        let air = profiles::region(
            "outer-forest",
            tbg_world_core::content::RegionBiome::Frontier,
        );
        let tuning = LunarTuning::default();
        let (mut below, mut above, mut threshold_cases) = (0, 0, 0);
        for offset in [0u16, 8_192, 16_384, 32_768, 49_152] {
            // Fifteen-minute steps over eight virtual days sweep every moon altitude.
            for step in 0..(8 * 96) {
                let time = WorldTime::at(step * 900_000);
                let celestial = Celestial::at(time, offset, 0.0, None);
                let light = CelestialLight::sample(celestial, air.sun_lux, &air, tuning);
                if celestial.moon.y <= 0.0 {
                    below += 1;
                    assert_eq!(
                        light.moon_strength, 0.0,
                        "directional moonlight below horizon"
                    );
                    assert_eq!(light.moon_illuminance, 0.0);
                    if !celestial.solar_key() {
                        assert!(!light.key(celestial, &air, tuning).shadows(true));
                    }
                } else {
                    above += 1;
                }
                let key = light.key(celestial, &air, tuning);
                if !celestial.solar_key() && key.shadows(false) {
                    threshold_cases += 1;
                    assert!(key.illuminance >= f32::from(tuning.shadow_min_illuminance_lux));
                }
            }
        }
        assert!(
            below > 0 && above > 0 && threshold_cases > 0,
            "the sweep must cover all cases"
        );
    }

    #[test]
    fn shadows_keep_their_state_between_the_on_and_off_thresholds() {
        let key = |illuminance| KeyLight {
            direction: Vec3::Y,
            up: Vec3::Z,
            color: Color::WHITE,
            illuminance,
            fog_color: Color::WHITE,
            shadow_on_lux: 140.0,
            shadow_off_lux: 112.0,
        };
        assert!(
            !key(120.0).shadows(false),
            "does not turn on below the on threshold"
        );
        assert!(
            key(120.0).shadows(true),
            "does not flicker off inside the band"
        );
        assert!(!key(100.0).shadows(true));
        assert!(key(150.0).shadows(false));
        assert!(!key(0.0).shadows(true), "no light, no shadows");
    }
}
