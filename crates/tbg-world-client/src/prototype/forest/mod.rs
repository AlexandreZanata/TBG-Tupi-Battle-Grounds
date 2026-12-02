//! Authored forest layout, simplified collision and shared static presentation.
//!
//! SR05: ground chunks are generated here (`terrain.rs`); trees, rocks, logs,
//! shrubs, ferns and grass are Asset Factory models resolved by registry ID,
//! so adding a model never needs Rust (C014, ART-012). Collision radii stay
//! in this layout, separate from the visual models.

mod geometry;
mod scatter;
mod scene;
mod schema;
mod terrain;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

use schema::{Kind, Layout, Prop};
pub(self) use schema::{TARGET_RADIUS, distance_to_path, ease, segment_distance_sq, smooth_path};

const SOURCE: &str = include_str!("../../../../../content/prototype/ancestral_forest.json");

#[derive(Resource)]
pub(super) struct Forest {
    layout: Layout,
    trail: Vec<Vec2>,
    props: Vec<Prop>,
}

impl Forest {
    pub(in crate::prototype) fn load() -> Result<Self, String> {
        let layout: Layout = serde_json::from_str(SOURCE).map_err(|error| error.to_string())?;
        layout.validate()?;
        let trail = smooth_path(&layout.trail);
        let mut forest = Self {
            props: layout.props.clone(),
            layout,
            trail,
        };
        forest.scatter();
        if !forest.walkable(forest.start(), forest.start(), 0.42)
            || !forest.clear_line(forest.start(), forest.target())
        {
            return Err("The forest start needs an open approach to the training target.".into());
        }
        Ok(forest)
    }

    pub(in crate::prototype) fn start(&self) -> Vec2 {
        self.layout.start.into()
    }

    pub(in crate::prototype) fn target(&self) -> Vec2 {
        self.layout.target.into()
    }

    pub(in crate::prototype) fn half_extent(&self) -> f32 {
        self.layout.half_extent_m
    }

    pub(in crate::prototype) fn trail(&self) -> &[Vec2] {
        &self.trail
    }

    pub(in crate::prototype) fn trail_half_width(&self) -> f32 {
        self.layout.trail_half_width_m
    }

    pub(in crate::prototype) fn clearing_center(&self) -> Vec2 {
        self.layout.clearing.center.into()
    }

    pub(in crate::prototype) fn clearing_radius(&self) -> f32 {
        self.layout.clearing.radius_m
    }

    /// 0 in the open, up to 1 under dense canopy; used to paint leaf litter.
    pub(in crate::prototype) fn canopy_cover(&self, at: Vec2) -> f32 {
        self.props
            .iter()
            .filter(|prop| matches!(prop.kind, Kind::Tree))
            .map(|prop| {
                let reach = 3.4 * prop.scale;
                ease(1.0 - at.distance(prop.at.into()) / reach) * 0.6
            })
            .sum::<f32>()
            .min(1.0)
    }

    pub(in crate::prototype) fn height(&self, x: f32, z: f32) -> f32 {
        let at = Vec2::new(x, z);
        let ground: f32 = self
            .layout
            .hills
            .iter()
            .map(|hill| {
                let radial = 1.0 - at.distance(hill.center.into()) / hill.radius_m;
                ease(radial) * hill.height_m
            })
            .sum();
        let flat_distance =
            at.distance(self.layout.clearing.center.into()) - self.layout.clearing.radius_m;
        let edge = at.abs().max_element() - self.layout.half_extent_m + 4.0;
        let ridge = ease(edge / 6.0) * (2.4 + 0.75 * (x * 0.31 - z * 0.27).cos());
        // Small undulations away from the trail and a worn, slightly sunken trail bed.
        let trail = distance_to_path(&self.trail, at) - self.layout.trail_half_width_m;
        let open = ease(flat_distance / 3.0) * ease(trail / 2.5);
        let bumps = (crate::scenery::ground::fractal(at * 0.21) - 0.5) * 0.9 * open;
        let worn = -0.07 * ease(-trail / 0.9);
        ground * ease(flat_distance / 5.0) + ridge + bumps + worn
    }

    pub(in crate::prototype) fn walkable(&self, from: Vec2, to: Vec2, radius: f32) -> bool {
        to.abs().max_element() + radius <= self.layout.half_extent_m - 1.1
            && segment_distance_sq(self.target(), from, to) >= (TARGET_RADIUS + radius).powi(2)
            && self.clear_segment(from, to, radius)
    }

    pub(in crate::prototype) fn clear_line(&self, from: Vec2, to: Vec2) -> bool {
        self.clear_segment(from, to, 0.0)
    }

    fn clear_segment(&self, from: Vec2, to: Vec2, margin: f32) -> bool {
        self.props.iter().all(|prop| {
            let radius = prop.kind.collider();
            radius == 0.0
                || segment_distance_sq(prop.at.into(), from, to)
                    >= (radius * prop.scale + margin).powi(2)
        })
    }
}
