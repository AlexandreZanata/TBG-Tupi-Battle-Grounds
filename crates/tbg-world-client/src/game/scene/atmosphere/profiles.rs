//! Regional base atmospheres and artistic hours, blended in linear light.

use bevy::prelude::*;
use tbg_world_core::climate::WorldTime;

use super::celestial::{hour, smooth};
use crate::game::landscape::horizon::Horizon;

/// Everything the sky dome, fog, sun, ambient and skylight take from the environment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Atmosphere {
    pub(crate) zenith: Vec3,
    pub(crate) horizon: Vec3,
    /// How much warmer the horizon gets on the sun's side.
    pub(crate) warmth: f32,
    /// Fog colour; the sky melts into it at the horizon.
    pub(crate) haze: Vec3,
    /// Height (radians above the horizon) of the low mist band.
    pub(crate) mist: f32,
    pub(crate) fog: Vec2,
    /// Sun-side fog glow: rgb and strength.
    pub(crate) fog_sun: Vec4,
    pub(crate) sun: Vec3,
    pub(crate) sun_lux: f32,
    pub(crate) ambient: Vec3,
    pub(crate) ambient_lux: f32,
    /// Image-based sky and ground bounce intensity.
    pub(crate) skylight: f32,
    pub(crate) cloud_lit: Vec3,
    pub(crate) cloud_shade: Vec3,
    pub(crate) cover: f32,
    pub(crate) softness: f32,
    pub(crate) cirrus: f32,
    /// The region's distant silhouettes (ADR-0068), from its landscape profile.
    pub(crate) silhouettes: Horizon,
    /// Extra haze over the distant silhouettes; weather raises it.
    pub(crate) ridge_mist: f32,
    pub(crate) brightness: f32,
}

/// Explorer City: warm, golden late-morning light and a dry amber haze.
const CAPITAL: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.29, 0.51, 0.78),
    horizon: Vec3::new(0.86, 0.84, 0.75),
    warmth: 0.9,
    haze: Vec3::new(0.73, 0.74, 0.66),
    mist: 0.045,
    fog: Vec2::new(34.0, 136.0),
    fog_sun: Vec4::new(1.0, 0.83, 0.60, 0.50),
    sun: Vec3::new(1.0, 0.91, 0.75),
    sun_lux: 10_900.0,
    ambient: Vec3::new(0.86, 0.87, 0.88),
    ambient_lux: 1_180.0,
    skylight: 380.0,
    cloud_lit: Vec3::new(1.0, 0.96, 0.88),
    cloud_shade: Vec3::new(0.66, 0.69, 0.76),
    cover: 0.40,
    softness: 0.16,
    cirrus: 0.45,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.6,
    brightness: 1.25,
};

/// Outer Forest: humid tropical day, towering cumulus, a green-teal haze.
const OUTER_FOREST: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.23, 0.49, 0.80),
    horizon: Vec3::new(0.74, 0.86, 0.83),
    warmth: 0.6,
    haze: Vec3::new(0.60, 0.72, 0.69),
    mist: 0.07,
    fog: Vec2::new(30.0, 130.0),
    fog_sun: Vec4::new(1.0, 0.86, 0.64, 0.44),
    sun: Vec3::new(1.0, 0.94, 0.80),
    sun_lux: 10_600.0,
    ambient: Vec3::new(0.80, 0.88, 0.90),
    ambient_lux: 1_200.0,
    skylight: 390.0,
    cloud_lit: Vec3::new(1.0, 0.98, 0.93),
    cloud_shade: Vec3::new(0.60, 0.67, 0.74),
    cover: 0.50,
    softness: 0.14,
    cirrus: 0.25,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.7,
    brightness: 1.25,
};

/// River Basin: wet, blue-green air, lower cloud and tepui walls fading into mist.
const RIVER_BASIN: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.30, 0.54, 0.76),
    horizon: Vec3::new(0.71, 0.84, 0.86),
    warmth: 0.4,
    haze: Vec3::new(0.56, 0.71, 0.73),
    mist: 0.11,
    fog: Vec2::new(22.0, 118.0),
    fog_sun: Vec4::new(1.0, 0.90, 0.74, 0.36),
    sun: Vec3::new(0.98, 0.94, 0.85),
    sun_lux: 9_800.0,
    ambient: Vec3::new(0.76, 0.88, 0.92),
    ambient_lux: 1_260.0,
    skylight: 410.0,
    cloud_lit: Vec3::new(0.96, 0.97, 0.96),
    cloud_shade: Vec3::new(0.58, 0.66, 0.72),
    cover: 0.58,
    softness: 0.22,
    cirrus: 0.15,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.9,
    brightness: 1.22,
};

/// Ancient Highlands: clear, cool air and a wide, low horizon.
const HIGHLANDS: Atmosphere = Atmosphere {
    zenith: Vec3::new(0.20, 0.44, 0.78),
    horizon: Vec3::new(0.78, 0.86, 0.90),
    warmth: 0.7,
    haze: Vec3::new(0.70, 0.78, 0.83),
    mist: 0.035,
    fog: Vec2::new(48.0, 142.0),
    fog_sun: Vec4::new(1.0, 0.88, 0.70, 0.40),
    sun: Vec3::new(1.0, 0.95, 0.86),
    sun_lux: 11_400.0,
    ambient: Vec3::new(0.82, 0.86, 0.94),
    ambient_lux: 1_150.0,
    skylight: 370.0,
    cloud_lit: Vec3::new(1.0, 0.98, 0.95),
    cloud_shade: Vec3::new(0.62, 0.68, 0.80),
    cover: 0.34,
    softness: 0.12,
    cirrus: 0.6,
    silhouettes: Horizon::NONE,
    ridge_mist: 0.5,
    brightness: 1.27,
};

/// The daytime profile of a region: the atmosphere its landscape profile names, with that
/// profile's distant silhouettes (ADR-0068). Unknown names (and the lobby) use the forest's.
pub(crate) fn region(key: &str, biome: tbg_world_core::content::RegionBiome) -> Atmosphere {
    let landscape = crate::game::landscape::resolve(key, biome);
    Atmosphere {
        silhouettes: Horizon::from_profile(&landscape.horizon, key),
        ..preset(&landscape.atmosphere).unwrap_or(OUTER_FOREST)
    }
}

/// An atmosphere table by its landscape-profile name.
pub(crate) fn preset(name: &str) -> Option<Atmosphere> {
    Some(match name {
        "capital" => CAPITAL,
        "outer-forest" => OUTER_FOREST,
        "river-basin" => RIVER_BASIN,
        "ancient-highlands" => HIGHLANDS,
        _ => return super::regional::preset(name),
    })
}

/// Artist-authored lighting and haze keys shared by all regions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TimeOfDay {
    FirstLight,
    Dawn,
    #[default]
    Day,
    Afternoon,
    Golden,
    Sunset,
    BlueHour,
    Night,
}

const HOURS: [(f32, TimeOfDay); 11] = [
    (0.0, TimeOfDay::Night),
    (4.0, TimeOfDay::Night),
    (5.15, TimeOfDay::FirstLight),
    (6.55, TimeOfDay::Dawn),
    (8.15, TimeOfDay::Day),
    (12.0, TimeOfDay::Day),
    (15.0, TimeOfDay::Afternoon),
    (17.0, TimeOfDay::Golden),
    (18.15, TimeOfDay::Sunset),
    (19.35, TimeOfDay::BlueHour),
    (21.0, TimeOfDay::Night),
];

pub(super) fn at_hour(base: Atmosphere, time: WorldTime) -> Atmosphere {
    let hour = hour(time);
    let upper = HOURS.partition_point(|(key, _)| *key <= hour);
    let (start, first) = HOURS[upper - 1];
    let (end, second) = HOURS
        .get(upper)
        .copied()
        .unwrap_or((24.0, TimeOfDay::Night));
    if first == second {
        return first.apply(base);
    }
    first
        .apply(base)
        .mix(&second.apply(base), smooth(start, end, hour))
}

impl TimeOfDay {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "first-light" => Self::FirstLight,
            "dawn" => Self::Dawn,
            "day" => Self::Day,
            "afternoon" => Self::Afternoon,
            "golden-hour" => Self::Golden,
            "sunset" => Self::Sunset,
            "blue-hour" => Self::BlueHour,
            "night" => Self::Night,
            _ => return None,
        })
    }

    pub(super) fn preview_hour(self) -> u64 {
        match self {
            Self::FirstLight => 5,
            Self::Dawn => 7,
            Self::Day => 11,
            Self::Afternoon => 15,
            Self::Golden => 17,
            Self::Sunset => 18,
            Self::BlueHour => 19,
            Self::Night => 23,
        }
    }

    /// Shift a daytime profile to this hour. The region's own character (haze hue, ridges,
    /// fog distance) is kept; sun, sky and cloud lighting move.
    pub(crate) fn apply(self, mut a: Atmosphere) -> Atmosphere {
        let (sun, lux, zenith, horizon, tint, (ambient_tint, fill, skylight), cloud) = match self {
            Self::Day => return a,
            Self::FirstLight => (
                Vec3::new(1.0, 0.70, 0.53),
                0.30,
                Vec3::new(0.14, 0.21, 0.42),
                Vec3::new(0.57, 0.42, 0.48),
                Vec3::new(0.62, 0.63, 0.75),
                (0.48, 1.04, 0.90),
                (Vec3::new(0.62, 0.50, 0.52), Vec3::new(0.31, 0.32, 0.45)),
            ),
            Self::Dawn => (
                Vec3::new(1.0, 0.72, 0.50),
                0.71,
                Vec3::new(0.36, 0.48, 0.70),
                Vec3::new(0.98, 0.76, 0.60),
                Vec3::new(1.06, 0.94, 0.90),
                (0.73, 1.0, 0.92),
                (Vec3::new(1.0, 0.80, 0.66), Vec3::new(0.52, 0.50, 0.60)),
            ),
            Self::Afternoon => (
                Vec3::new(1.0, 0.88, 0.70),
                0.95,
                a.zenith,
                a.horizon * Vec3::new(1.03, 0.99, 0.94),
                Vec3::new(1.02, 1.0, 0.96),
                (0.95, 0.95, 0.95),
                (Vec3::new(1.0, 0.93, 0.82), a.cloud_shade),
            ),
            Self::Golden => (
                Vec3::new(1.0, 0.74, 0.46),
                0.78,
                a.zenith * Vec3::new(0.99, 0.91, 0.94),
                Vec3::new(0.98, 0.73, 0.49),
                Vec3::new(1.06, 0.89, 0.79),
                (0.77, 0.95, 0.83),
                (Vec3::new(1.0, 0.83, 0.62), Vec3::new(0.55, 0.52, 0.57)),
            ),
            Self::Sunset => (
                Vec3::new(1.0, 0.58, 0.32),
                0.35,
                Vec3::new(0.26, 0.34, 0.58),
                Vec3::new(1.0, 0.62, 0.40),
                Vec3::new(1.10, 0.86, 0.76),
                (0.52, 0.88, 0.78),
                (Vec3::new(1.0, 0.66, 0.44), Vec3::new(0.42, 0.36, 0.48)),
            ),
            Self::BlueHour => (
                Vec3::new(0.64, 0.74, 1.0),
                0.04,
                Vec3::new(0.075, 0.14, 0.30),
                Vec3::new(0.28, 0.32, 0.53),
                Vec3::new(0.44, 0.51, 0.73),
                (0.42, 1.10, 0.85),
                (Vec3::new(0.30, 0.36, 0.54), Vec3::new(0.11, 0.15, 0.27)),
            ),
            Self::Night => (
                Vec3::new(0.62, 0.72, 1.0),
                0.035,
                Vec3::new(0.038, 0.067, 0.13),
                Vec3::new(0.11, 0.17, 0.27),
                Vec3::new(0.22, 0.30, 0.46),
                (0.37, 1.36, 0.84),
                (Vec3::new(0.18, 0.23, 0.35), Vec3::new(0.07, 0.10, 0.18)),
            ),
        };
        a.sun = sun;
        a.sun_lux *= lux;
        a.zenith = zenith;
        a.horizon = horizon;
        a.haze *= tint;
        a.silhouettes.tint = (a.silhouettes.tint.truncate() * tint).extend(a.silhouettes.tint.w);
        a.silhouettes.accent *= tint;
        a.fog_sun = sun.extend(a.fog_sun.w);
        // Keep nearby geometry readable in the new-moon and overcast cases.
        // The sky palette and directional light still establish the time of day.
        a.ambient = a
            .ambient
            .lerp(Vec3::new(0.60, 0.72, 0.95), 1.0 - ambient_tint);
        a.ambient_lux *= fill;
        a.skylight *= skylight;
        (a.cloud_lit, a.cloud_shade) = cloud;
        a
    }
}

impl Atmosphere {
    /// Blend towards `to`; `t` = 0 keeps `self`, 1 gives `to`.
    pub(crate) fn mix(&self, to: &Self, t: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self {
            zenith: mix_color(self.zenith, to.zenith, t),
            horizon: mix_color(self.horizon, to.horizon, t),
            warmth: f(self.warmth, to.warmth),
            haze: mix_color(self.haze, to.haze, t),
            mist: f(self.mist, to.mist),
            fog: self.fog.lerp(to.fog, t),
            fog_sun: mix_color(self.fog_sun.truncate(), to.fog_sun.truncate(), t)
                .extend(f(self.fog_sun.w, to.fog_sun.w)),
            sun: mix_color(self.sun, to.sun, t),
            sun_lux: f(self.sun_lux, to.sun_lux),
            ambient: mix_color(self.ambient, to.ambient, t),
            ambient_lux: f(self.ambient_lux, to.ambient_lux),
            skylight: f(self.skylight, to.skylight),
            cloud_lit: mix_color(self.cloud_lit, to.cloud_lit, t),
            cloud_shade: mix_color(self.cloud_shade, to.cloud_shade, t),
            cover: f(self.cover, to.cover),
            softness: f(self.softness, to.softness),
            cirrus: f(self.cirrus, to.cirrus),
            silhouettes: self.silhouettes.mix(&to.silhouettes, t),
            ridge_mist: f(self.ridge_mist, to.ridge_mist),
            brightness: f(self.brightness, to.brightness),
        }
    }
}

fn mix_color(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    let a = Color::srgb(a.x, a.y, a.z).to_linear();
    let b = Color::srgb(b.x, b.y, b.z).to_linear();
    let mixed = Color::linear_rgb(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
    )
    .to_srgba();
    Vec3::new(mixed.red, mixed.green, mixed.blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_region_keeps_fog_inside_the_sky_dome() {
        let catalog = crate::game::catalog::load().unwrap();
        for definition in catalog.regions() {
            let key = definition.key();
            let day = region(key, definition.biome());
            // Geometry hidden by the dome must already be fully fogged.
            assert!(day.fog.y < super::super::super::sky::DOME_RADIUS_M, "{key}");
            assert_eq!(TimeOfDay::Day.apply(day), day);
        }
    }

    #[test]
    fn midnight_keeps_fill_and_palette_is_periodic() {
        let base = region("capital", tbg_world_core::content::RegionBiome::Frontier);
        let near_midnight = at_hour(base, WorldTime::at(86_399_999));
        let midnight = at_hour(base, WorldTime::at(86_400_000));
        assert_eq!(near_midnight, midnight);
        assert!(midnight.ambient_lux >= 1_500.0 && midnight.zenith.max_element() < 0.16);
    }
}
