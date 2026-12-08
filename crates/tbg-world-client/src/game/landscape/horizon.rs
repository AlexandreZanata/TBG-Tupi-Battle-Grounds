//! The FAR layer's uniform-ready shape (ADR-0068): silhouette family weights, tier rings,
//! colours and valley gaps from a landscape profile, blended between regions like the rest of
//! the atmosphere and packed into the sky dome's parameters.

use bevy::prelude::*;

use super::profile;

/// One region's distant silhouettes, in the units `sky.wesl` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Horizon {
    /// Hills, dunes, mesas, peaks.
    pub families_a: Vec4,
    /// Cones, canopy, forts, ash plume.
    pub families_b: Vec4,
    /// Far, middle and near silhouette heights (m) and the feature frequency.
    pub heights: Vec4,
    /// Far, middle and near ring radii (m) and the snowline (share of the tier height).
    pub rings: Vec4,
    /// Base colour (sRGB) and the depth of the valley gaps.
    pub tint: Vec4,
    /// Snow, crown or strata accent (sRGB).
    pub accent: Vec3,
    /// Bearing and half-width (radians, shader convention) of up to two gaps.
    pub gaps: Vec4,
    /// Region-specific hash salt; not blended.
    pub seed: f32,
}

impl Horizon {
    /// A neutral low ridge, used before any region is known.
    pub(in crate::game) const NONE: Self = Self {
        families_a: Vec4::new(1.0, 0.0, 0.0, 0.0),
        families_b: Vec4::ZERO,
        heights: Vec4::new(120.0, 50.0, 14.0, 1.0),
        rings: Vec4::new(1800.0, 900.0, 420.0, 1.0),
        tint: Vec4::new(0.32, 0.44, 0.36, 0.0),
        accent: Vec3::new(0.9, 0.94, 0.98),
        gaps: Vec4::ZERO,
        seed: 0.0,
    };

    pub(in crate::game) fn from_profile(horizon: &profile::Horizon, key: &str) -> Self {
        let f = horizon.families;
        let [far, mid, near] = horizon.tiers;
        let gap = |index: usize| {
            horizon.gaps.get(index).map_or(Vec2::ZERO, |gap| {
                Vec2::new(bearing(gap.azimuth_deg), (gap.width_deg * 0.5).to_radians())
            })
        };
        let depth = horizon.gaps.iter().map(|gap| gap.depth).fold(0.0, f32::max);
        Self {
            families_a: Vec4::new(f.hills, f.dunes, f.mesas, f.peaks),
            families_b: Vec4::new(f.cones, f.canopy, f.forts, horizon.plume),
            heights: Vec4::new(far.height_m, mid.height_m, near.height_m, horizon.roughness),
            rings: Vec4::new(
                far.distance_m,
                mid.distance_m,
                near.distance_m,
                horizon.snowline,
            ),
            tint: Vec3::from(horizon.tint).extend(depth),
            accent: Vec3::from(horizon.accent),
            gaps: gap(0).extend(0.0).extend(0.0) + Vec4::new(0.0, 0.0, gap(1).x, gap(1).y),
            seed: (key.bytes().fold(0x811c_9dc5_u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            }) % 65_521) as f32,
        }
    }

    /// Blend towards `to`. Shapes cross-fade through their weights; the seed switches at once.
    pub(in crate::game) fn mix(&self, to: &Self, t: f32) -> Self {
        let gaps = if t < 0.5 { self.gaps } else { to.gaps };
        Self {
            families_a: self.families_a.lerp(to.families_a, t),
            families_b: self.families_b.lerp(to.families_b, t),
            heights: self.heights.lerp(to.heights, t),
            rings: self.rings.lerp(to.rings, t),
            tint: self.tint.lerp(to.tint, t),
            accent: self.accent.lerp(to.accent, t),
            gaps,
            seed: to.seed,
        }
    }
}

/// Compass bearing (0 north = +z, 90 east = +x) to the shader's ring angle `atan2(z, x)`.
fn bearing(degrees: f32) -> f32 {
    let radians = (90.0 - degrees).to_radians();
    (radians + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearings_follow_the_compass() {
        assert!(
            (bearing(0.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "north is +z"
        );
        assert!(bearing(90.0).abs() < 1e-5, "east is +x");
        assert!((bearing(180.0) + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    }
}
