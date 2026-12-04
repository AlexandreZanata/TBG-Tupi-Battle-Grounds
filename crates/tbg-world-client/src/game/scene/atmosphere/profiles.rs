//! Declarative atmosphere table (ENV06): one daytime profile per online region, plus the
//! prepared time-of-day and weather modifiers that later phases will drive from a world clock.
//!
//! Colours are sRGB. Every profile keeps the same daytime sun direction so shadows, the IBL
//! highlight and the sky disk agree; only the prepared modifiers lower the sun.

use bevy::prelude::*;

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
    /// Light pitch (radians below the horizon plane, Bevy YXZ euler x).
    pub(crate) sun_pitch: f32,
    pub(crate) ambient: Vec3,
    pub(crate) ambient_lux: f32,
    /// Image-based sky and ground bounce intensity.
    pub(crate) skylight: f32,
    pub(crate) cloud_lit: Vec3,
    pub(crate) cloud_shade: Vec3,
    pub(crate) cover: f32,
    pub(crate) softness: f32,
    pub(crate) cirrus: f32,
    /// Far, middle and near ridge heights (radians above the horizon).
    pub(crate) ridges: Vec3,
    pub(crate) roughness: f32,
    pub(crate) ridge_tint: Vec3,
    pub(crate) ridge_mist: f32,
    pub(crate) brightness: f32,
}

const DAY_PITCH: f32 = -0.80;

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
    sun_pitch: DAY_PITCH,
    ambient: Vec3::new(0.86, 0.87, 0.88),
    ambient_lux: 1_180.0,
    skylight: 380.0,
    cloud_lit: Vec3::new(1.0, 0.96, 0.88),
    cloud_shade: Vec3::new(0.66, 0.69, 0.76),
    cover: 0.40,
    softness: 0.16,
    cirrus: 0.45,
    ridges: Vec3::new(0.105, 0.072, 0.034),
    roughness: 1.0,
    ridge_tint: Vec3::new(0.42, 0.50, 0.40),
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
    sun_pitch: DAY_PITCH,
    ambient: Vec3::new(0.80, 0.88, 0.90),
    ambient_lux: 1_200.0,
    skylight: 390.0,
    cloud_lit: Vec3::new(1.0, 0.98, 0.93),
    cloud_shade: Vec3::new(0.60, 0.67, 0.74),
    cover: 0.50,
    softness: 0.14,
    cirrus: 0.25,
    ridges: Vec3::new(0.085, 0.105, 0.058),
    roughness: 1.6,
    ridge_tint: Vec3::new(0.30, 0.45, 0.35),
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
    sun_pitch: DAY_PITCH,
    ambient: Vec3::new(0.76, 0.88, 0.92),
    ambient_lux: 1_260.0,
    skylight: 410.0,
    cloud_lit: Vec3::new(0.96, 0.97, 0.96),
    cloud_shade: Vec3::new(0.58, 0.66, 0.72),
    cover: 0.58,
    softness: 0.22,
    cirrus: 0.15,
    ridges: Vec3::new(0.13, 0.08, 0.04),
    roughness: 0.8,
    ridge_tint: Vec3::new(0.34, 0.50, 0.50),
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
    sun_pitch: DAY_PITCH,
    ambient: Vec3::new(0.82, 0.86, 0.94),
    ambient_lux: 1_150.0,
    skylight: 370.0,
    cloud_lit: Vec3::new(1.0, 0.98, 0.95),
    cloud_shade: Vec3::new(0.62, 0.68, 0.80),
    cover: 0.34,
    softness: 0.12,
    cirrus: 0.6,
    ridges: Vec3::new(0.06, 0.04, 0.022),
    roughness: 0.6,
    ridge_tint: Vec3::new(0.42, 0.50, 0.52),
    ridge_mist: 0.5,
    brightness: 1.27,
};

/// The daytime profile of a region; unknown regions (and the lobby) use the forest's.
pub(crate) fn region(key: &str) -> Atmosphere {
    match key {
        "capital" => CAPITAL,
        "river-basin" => RIVER_BASIN,
        "ancient-highlands" => HIGHLANDS,
        _ => OUTER_FOREST,
    }
}

/// Prepared hour profiles. Only `Day` is live in this milestone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TimeOfDay {
    Dawn,
    #[default]
    Day,
    Afternoon,
    Sunset,
    Night,
}

/// Prepared weather profiles. Only `Clear` is live in this milestone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Weather {
    #[default]
    Clear,
    Overcast,
    Rain,
}

impl TimeOfDay {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "dawn" => Self::Dawn,
            "day" => Self::Day,
            "afternoon" => Self::Afternoon,
            "sunset" => Self::Sunset,
            "night" => Self::Night,
            _ => return None,
        })
    }

    /// Shift a daytime profile to this hour. The region's own character (haze hue, ridges,
    /// fog distance) is kept; sun, sky and cloud lighting move.
    pub(crate) fn apply(self, mut a: Atmosphere) -> Atmosphere {
        let (sun, lux, pitch, zenith, horizon, tint, ambient, cloud) = match self {
            Self::Day => return a,
            Self::Dawn => (
                Vec3::new(1.0, 0.72, 0.50),
                0.45,
                -0.22,
                Vec3::new(0.36, 0.48, 0.70),
                Vec3::new(0.98, 0.76, 0.60),
                Vec3::new(1.06, 0.94, 0.90),
                0.60,
                (Vec3::new(1.0, 0.80, 0.66), Vec3::new(0.52, 0.50, 0.60)),
            ),
            Self::Afternoon => (
                Vec3::new(1.0, 0.88, 0.70),
                0.95,
                -0.62,
                a.zenith,
                a.horizon * Vec3::new(1.03, 0.99, 0.94),
                Vec3::new(1.02, 1.0, 0.96),
                0.95,
                (Vec3::new(1.0, 0.93, 0.82), a.cloud_shade),
            ),
            Self::Sunset => (
                Vec3::new(1.0, 0.58, 0.32),
                0.35,
                -0.12,
                Vec3::new(0.26, 0.34, 0.58),
                Vec3::new(1.0, 0.62, 0.40),
                Vec3::new(1.10, 0.86, 0.76),
                0.45,
                (Vec3::new(1.0, 0.66, 0.44), Vec3::new(0.42, 0.36, 0.48)),
            ),
            Self::Night => (
                Vec3::new(0.62, 0.72, 1.0),
                0.035,
                -0.90,
                Vec3::new(0.02, 0.04, 0.09),
                Vec3::new(0.08, 0.12, 0.18),
                Vec3::new(0.16, 0.18, 0.24),
                0.12,
                (Vec3::new(0.20, 0.24, 0.32), Vec3::new(0.06, 0.08, 0.12)),
            ),
        };
        a.sun = sun;
        a.sun_lux *= lux;
        a.sun_pitch = pitch;
        a.zenith = zenith;
        a.horizon = horizon;
        a.haze *= tint;
        a.ridge_tint *= tint;
        a.fog_sun = sun.extend(a.fog_sun.w);
        a.ambient_lux *= ambient;
        a.skylight *= ambient;
        (a.cloud_lit, a.cloud_shade) = cloud;
        a
    }
}

impl Weather {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "clear" => Self::Clear,
            "overcast" => Self::Overcast,
            "rain" => Self::Rain,
            _ => return None,
        })
    }

    pub(crate) fn apply(self, mut a: Atmosphere) -> Atmosphere {
        let (cover, dim, fog, grey) = match self {
            Self::Clear => return a,
            Self::Overcast => (0.86, 0.45, 0.80, 0.45),
            Self::Rain => (0.95, 0.25, 0.58, 0.65),
        };
        let grey_of = |c: Vec3| c.lerp(Vec3::splat(c.dot(Vec3::new(0.30, 0.59, 0.11))), grey);
        a.cover = cover;
        a.softness = 0.30;
        a.cirrus = 0.0;
        a.sun_lux *= dim;
        a.fog *= fog;
        a.haze = grey_of(a.haze);
        a.zenith = grey_of(a.zenith).lerp(a.haze, 0.5);
        a.horizon = grey_of(a.horizon);
        a.cloud_lit = grey_of(a.cloud_lit) * (1.0 - grey * 0.3);
        a.cloud_shade = grey_of(a.cloud_shade) * (1.0 - grey * 0.4);
        a.fog_sun.w *= dim;
        a
    }
}

impl Atmosphere {
    /// Blend towards `to`; `t` = 0 keeps `self`, 1 gives `to`.
    pub(crate) fn mix(&self, to: &Self, t: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self {
            zenith: self.zenith.lerp(to.zenith, t),
            horizon: self.horizon.lerp(to.horizon, t),
            warmth: f(self.warmth, to.warmth),
            haze: self.haze.lerp(to.haze, t),
            mist: f(self.mist, to.mist),
            fog: self.fog.lerp(to.fog, t),
            fog_sun: self.fog_sun.lerp(to.fog_sun, t),
            sun: self.sun.lerp(to.sun, t),
            sun_lux: f(self.sun_lux, to.sun_lux),
            sun_pitch: f(self.sun_pitch, to.sun_pitch),
            ambient: self.ambient.lerp(to.ambient, t),
            ambient_lux: f(self.ambient_lux, to.ambient_lux),
            skylight: f(self.skylight, to.skylight),
            cloud_lit: self.cloud_lit.lerp(to.cloud_lit, t),
            cloud_shade: self.cloud_shade.lerp(to.cloud_shade, t),
            cover: f(self.cover, to.cover),
            softness: f(self.softness, to.softness),
            cirrus: f(self.cirrus, to.cirrus),
            ridges: self.ridges.lerp(to.ridges, t),
            roughness: f(self.roughness, to.roughness),
            ridge_tint: self.ridge_tint.lerp(to.ridge_tint, t),
            ridge_mist: f(self.ridge_mist, to.ridge_mist),
            brightness: f(self.brightness, to.brightness),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_region_keeps_the_daytime_sun_and_fog_inside_the_sky_dome() {
        for key in [
            "capital",
            "outer-forest",
            "river-basin",
            "ancient-highlands",
        ] {
            let day = region(key);
            assert_eq!(day.sun_pitch, DAY_PITCH, "{key}");
            // Geometry hidden by the dome must already be fully fogged.
            assert!(day.fog.y < super::super::super::sky::DOME_RADIUS_M, "{key}");
            assert_eq!(TimeOfDay::Day.apply(day), day);
            assert_eq!(Weather::Clear.apply(day), day);
        }
        let night = TimeOfDay::Night.apply(region("capital"));
        assert!(night.sun_lux < 1_000.0 && night.zenith.max_element() < 0.1);
    }
}
