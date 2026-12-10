//! The shared visual frame of Explorer City and its two adjoining road sectors.

use bevy::prelude::*;
use tbg_world_core::content::RegionDefinition;

use crate::game::world_layout::{Layout, smoothstep};

pub(super) const SECTORS: [&str; 3] = ["beginners-city", "capital", "outer-forest"];

/// The visual edge or edges of one sector, in its local metres.
#[derive(Clone, Copy, Default)]
pub(super) struct Cut {
    low: Option<f32>,
    high: Option<f32>,
}

impl Cut {
    pub(super) fn for_region(region: &RegionDefinition) -> Self {
        // The world planes stay fixed while the authoritative collision collar can overlap.
        let origin = offset(region).x;
        match region.key() {
            "beginners-city" => Self {
                low: None,
                high: Some(-80.0 - origin),
            },
            "capital" => Self {
                low: Some(-80.0 - origin),
                high: Some(100.0 - origin),
            },
            "outer-forest" => Self {
                low: Some(100.0 - origin),
                high: None,
            },
            _ => Self::default(),
        }
    }

    pub(super) fn range(self) -> [f32; 2] {
        [
            self.low.unwrap_or(f32::NEG_INFINITY),
            self.high.unwrap_or(f32::INFINITY),
        ]
    }

    pub(super) fn contains(self, x: f32) -> bool {
        let [low, high] = self.range();
        low <= x && x <= high
    }

    /// The walking lane and its shoulders stay clear of procedural border dressing.
    pub(super) fn corridor(self, at: Vec2) -> bool {
        let [low, high] = self.range();
        let from_seam = (at.x - low).abs().min((at.x - high).abs());
        from_seam <= 14.0 && at.y.abs() <= 8.0
    }

    /// Both sectors meet the same level floor, with a short blend into their relief.
    pub(super) fn height(self, layout: &Layout, at: Vec2) -> f32 {
        if self.low.is_none() && self.high.is_none() {
            return layout.height(at);
        }
        let [low, high] = self.range();
        let distance = (at.x - low).abs().min((at.x - high).abs());
        layout.height(at) * smoothstep(0.0, 6.0, distance)
    }

    pub(super) fn normal(self, layout: &Layout, at: Vec2) -> Vec3 {
        if self.low.is_none() && self.high.is_none() {
            return layout.relief.normal(at);
        }
        let [low, high] = self.range();
        let e = 0.5;
        let west = Vec2::new((at.x - e).max(low), at.y);
        let east = Vec2::new((at.x + e).min(high), at.y);
        let dx = (self.height(layout, east) - self.height(layout, west)) / (east.x - west.x);
        let dz = (self.height(layout, at + Vec2::Y * e) - self.height(layout, at - Vec2::Y * e))
            / (2.0 * e);
        Vec3::new(-dx, 1.0, -dz).normalize()
    }
}

pub(super) fn offset(region: &RegionDefinition) -> Vec2 {
    if !SECTORS.contains(&region.key()) {
        return Vec2::ZERO;
    }
    let origin = region.world_origin();
    Vec2::new(origin.x_cm as f32, origin.z_cm as f32) * 0.01
}

pub(super) fn plane(offset: Vec2) -> Vec3 {
    Vec3::new(offset.x, 0.0, offset.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_city_edges_have_no_gap_or_vertical_step() {
        let catalog = crate::game::catalog::load().unwrap();
        let city = catalog.region("capital").unwrap();
        let city_layout = crate::game::world_layout::build(city, &catalog);
        let city_cut = Cut::for_region(city);
        for (neighbor_key, city_x) in [("beginners-city", -80_f32), ("outer-forest", 100.)] {
            let neighbor = catalog.region(neighbor_key).unwrap();
            let layout = crate::game::world_layout::build(neighbor, &catalog);
            let cut = Cut::for_region(neighbor);
            let local_x = city_x + offset(city).x - offset(neighbor).x;
            for z in [-12., 0., 12.] {
                assert!(city_cut.contains(city_x) && cut.contains(local_x));
                assert_eq!(city_cut.height(&city_layout, Vec2::new(city_x, z)), 0.);
                assert_eq!(cut.height(&layout, Vec2::new(local_x, z)), 0.);
            }
            let outward = city_x.signum();
            assert!(!city_cut.contains(city_x + outward * 0.5));
            assert!(cut.contains(local_x + outward * 0.5));
            for z in [-6.5, 6.5] {
                assert!(city_cut.corridor(Vec2::new(city_x - outward * 8., z)));
                assert!(cut.corridor(Vec2::new(local_x + outward * 8., z)));
            }
        }
    }
}
