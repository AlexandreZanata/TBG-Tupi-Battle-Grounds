//! Biome and regional base atmospheres added for living biomes (ADR-0068): warm dust over the
//! sand desert, cold blue mist over the frozen desert, ash haze over the scorched lands, dry
//! ochre air around Bandit City, deep green mist along the trails, and the clear river and
//! highland air of the Ancestral Arena. Landscape profiles name them; hours and weather shade
//! them exactly as they shade the original four.

use bevy::prelude::*;

use super::profiles::Atmosphere;
use crate::game::landscape::horizon::Horizon;

const SAND_DESERT: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.30, 0.52, 0.80),
    horizon: Vec3::new(0.93, 0.85, 0.70),
    warmth: 1.0,
    haze: Vec3::new(0.86, 0.78, 0.62),
    mist: 0.05,
    fog: Vec2::new(44.0, 146.0),
    fog_sun: Vec4::new(1.0, 0.86, 0.62, 0.55),
    sun: Vec3::new(1.0, 0.93, 0.80),
    sun_lux: 12_200.0,
    ambient: Vec3::new(0.94, 0.88, 0.80),
    ambient_lux: 1_220.0,
    skylight: 390.0,
    cloud_lit: Vec3::new(1.0, 0.97, 0.90),
    cloud_shade: Vec3::new(0.72, 0.70, 0.72),
    cover: 0.18,
    softness: 0.18,
    cirrus: 0.55,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.5,
    brightness: 1.26,
};

const FROZEN_DESERT: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.34, 0.50, 0.72),
    horizon: Vec3::new(0.80, 0.86, 0.93),
    warmth: 0.35,
    haze: Vec3::new(0.74, 0.81, 0.89),
    mist: 0.10,
    fog: Vec2::new(26.0, 122.0),
    fog_sun: Vec4::new(0.95, 0.92, 0.88, 0.32),
    sun: Vec3::new(0.96, 0.95, 0.94),
    sun_lux: 10_000.0,
    ambient: Vec3::new(0.80, 0.88, 1.0),
    ambient_lux: 1_320.0,
    skylight: 420.0,
    cloud_lit: Vec3::new(0.97, 0.98, 1.0),
    cloud_shade: Vec3::new(0.62, 0.68, 0.78),
    cover: 0.62,
    softness: 0.26,
    cirrus: 0.3,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.85,
    brightness: 1.18,
};

const SCORCHED_LANDS: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.36, 0.42, 0.52),
    horizon: Vec3::new(0.78, 0.66, 0.54),
    warmth: 1.1,
    haze: Vec3::new(0.62, 0.55, 0.50),
    mist: 0.09,
    fog: Vec2::new(24.0, 112.0),
    fog_sun: Vec4::new(1.0, 0.70, 0.44, 0.58),
    sun: Vec3::new(1.0, 0.82, 0.62),
    sun_lux: 8_900.0,
    ambient: Vec3::new(0.90, 0.80, 0.74),
    ambient_lux: 1_150.0,
    skylight: 330.0,
    cloud_lit: Vec3::new(0.86, 0.80, 0.74),
    cloud_shade: Vec3::new(0.46, 0.43, 0.44),
    cover: 0.55,
    softness: 0.30,
    cirrus: 0.1,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.8,
    brightness: 1.12,
};

const BANDIT_CITY: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.33, 0.50, 0.74),
    horizon: Vec3::new(0.90, 0.78, 0.62),
    warmth: 1.0,
    haze: Vec3::new(0.78, 0.68, 0.56),
    mist: 0.06,
    fog: Vec2::new(36.0, 134.0),
    fog_sun: Vec4::new(1.0, 0.80, 0.55, 0.56),
    sun: Vec3::new(1.0, 0.89, 0.72),
    sun_lux: 11_400.0,
    ambient: Vec3::new(0.92, 0.84, 0.76),
    ambient_lux: 1_180.0,
    skylight: 360.0,
    cloud_lit: Vec3::new(1.0, 0.95, 0.86),
    cloud_shade: Vec3::new(0.66, 0.62, 0.62),
    cover: 0.28,
    softness: 0.20,
    cirrus: 0.4,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.55,
    brightness: 1.22,
};

const TRAIL_FOREST: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.24, 0.48, 0.76),
    horizon: Vec3::new(0.72, 0.84, 0.80),
    warmth: 0.55,
    haze: Vec3::new(0.57, 0.69, 0.64),
    mist: 0.09,
    fog: Vec2::new(26.0, 124.0),
    fog_sun: Vec4::new(1.0, 0.88, 0.66, 0.42),
    sun: Vec3::new(1.0, 0.94, 0.80),
    sun_lux: 10_300.0,
    ambient: Vec3::new(0.78, 0.88, 0.88),
    ambient_lux: 1_220.0,
    skylight: 395.0,
    cloud_lit: Vec3::new(1.0, 0.98, 0.93),
    cloud_shade: Vec3::new(0.58, 0.66, 0.72),
    cover: 0.52,
    softness: 0.16,
    cirrus: 0.2,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.8,
    brightness: 1.24,
};

const BEGINNERS_CITY: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.27, 0.51, 0.80),
    horizon: Vec3::new(0.82, 0.86, 0.78),
    warmth: 0.8,
    haze: Vec3::new(0.68, 0.75, 0.68),
    mist: 0.05,
    fog: Vec2::new(34.0, 136.0),
    fog_sun: Vec4::new(1.0, 0.85, 0.62, 0.48),
    sun: Vec3::new(1.0, 0.92, 0.77),
    sun_lux: 10_800.0,
    ambient: Vec3::new(0.84, 0.88, 0.88),
    ambient_lux: 1_190.0,
    skylight: 385.0,
    cloud_lit: Vec3::new(1.0, 0.97, 0.90),
    cloud_shade: Vec3::new(0.64, 0.69, 0.76),
    cover: 0.42,
    softness: 0.15,
    cirrus: 0.4,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.65,
    brightness: 1.25,
};

const ANCESTRAL_ARENA: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.25, 0.48, 0.79),
    horizon: Vec3::new(0.82, 0.85, 0.84),
    warmth: 0.85,
    haze: Vec3::new(0.68, 0.75, 0.76),
    mist: 0.06,
    fog: Vec2::new(40.0, 140.0),
    fog_sun: Vec4::new(1.0, 0.86, 0.64, 0.46),
    sun: Vec3::new(1.0, 0.93, 0.80),
    sun_lux: 11_000.0,
    ambient: Vec3::new(0.82, 0.87, 0.92),
    ambient_lux: 1_170.0,
    skylight: 380.0,
    cloud_lit: Vec3::new(1.0, 0.97, 0.92),
    cloud_shade: Vec3::new(0.62, 0.68, 0.78),
    cover: 0.38,
    softness: 0.14,
    cirrus: 0.5,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.6,
    brightness: 1.26,
};

pub(super) fn preset(name: &str) -> Option<Atmosphere> {
    Some(match name {
        "sand-desert" => SAND_DESERT,
        "frozen-desert" => FROZEN_DESERT,
        "scorched-lands" => SCORCHED_LANDS,
        "bandit-city" => BANDIT_CITY,
        "trail-forest" => TRAIL_FOREST,
        "beginners-city" => BEGINNERS_CITY,
        "ancestral-arena" => ANCESTRAL_ARENA,
        _ => return None,
    })
}
