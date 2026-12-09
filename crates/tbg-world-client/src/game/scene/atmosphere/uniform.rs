//! The sky dome's uniform for one shared atmosphere (ADR-0068 adds the FAR silhouettes, the
//! eye offset for parallax and the per-profile gaps; see `SkyDome::params` for the layout).

use bevy::prelude::*;

use super::{celestial::Celestial, profiles::Atmosphere, srgb};

fn linear(c: Vec3) -> Vec3 {
    let l = srgb(c).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// Pack one shared atmosphere into the dome's uniform layout (see `SkyDome::params`).
pub(super) fn pack(
    a: &Atmosphere,
    celestial: Celestial,
    tier: u8,
    cloud: [Vec4; 2],
    eye: Vec3,
) -> [Vec4; super::super::sky::PARAMS] {
    let h = &a.silhouettes;
    [
        linear(a.zenith).extend(a.brightness),
        linear(a.horizon).extend(a.warmth * celestial.daybreak),
        linear(a.haze).extend(a.mist),
        linear(a.cloud_lit).extend(a.cover),
        linear(a.cloud_shade).extend(a.softness),
        Vec4::new(0.0, a.cirrus, f32::from(tier), 1.0),
        h.heights,
        linear(h.tint.truncate()).extend(a.ridge_mist),
        celestial.sun.extend(celestial.daybreak),
        celestial.moon.extend(celestial.moon_visibility),
        cloud[0],
        cloud[1],
        linear(a.sun).extend(celestial.sun_strength),
        celestial.moon_right.extend(celestial.illuminated_fraction),
        h.families_a,
        h.families_b,
        Vec4::new(eye.x, eye.z, eye.y, h.seed),
        h.rings,
        linear(h.accent).extend(h.tint.w),
        h.gaps,
    ]
}
