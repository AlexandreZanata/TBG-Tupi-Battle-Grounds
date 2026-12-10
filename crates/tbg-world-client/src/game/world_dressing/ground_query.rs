//! Queries on the dressed ground (ADR-0068): its one height function, normal, bounds and
//! surface kind, and where a view ray meets it, so cursor moves, reticle commands and counter
//! clicks land on the relief the player sees rather than a flat plane beneath it.

use bevy::prelude::*;

use super::{Dressing, world_layout};
use crate::game::cues::Surface;

/// Half-weight distances of the painted wet margin, worn route and plaza edge (ground splat).
const WET_MARGIN_M: f32 = 0.7;
const WORN_PATH_M: f32 = 1.0;
const PLAZA_EDGE_M: f32 = 1.0;

impl Dressing {
    pub(in crate::game) fn height_at(&self, at: Vec2) -> Option<f32> {
        let (sector, local) = self.ground_at(at)?;
        Some(sector.cut.height(&sector.layout, local))
    }

    /// `at` moved onto the dressed ground; unchanged before a region is dressed (ADR-0068).
    pub(in crate::game) fn lift(&self, at: Vec3) -> Vec3 {
        self.height_at(at.xz())
            .map_or(at, |height| at.with_y(height))
    }

    /// The unit ground normal at `at`, straight up before a region is dressed.
    pub(in crate::game) fn normal_at(&self, at: Vec2) -> Vec3 {
        self.ground_at(at).map_or(Vec3::Y, |(sector, local)| {
            sector.cut.normal(&sector.layout, local)
        })
    }

    /// The walkable bounds of the dressed region, in meters.
    pub(in crate::game) fn bounds(&self) -> Option<Rect> {
        self.active().map(|sector| sector.layout.bounds)
    }

    /// Footprints of the dressed region's buildings, in meters.
    pub(in crate::game) fn buildings(&self) -> &[Rect] {
        self.active()
            .map_or(&[], |sector| sector.layout.buildings.as_slice())
    }

    /// Micro-habitats of the dressed region (ENV10), for ambient wildlife and spot ambience.
    pub(in crate::game) fn micro(&self) -> &[world_layout::MicroHabitat] {
        self.active().map_or(&[], |sector| &sector.layout.micro)
    }

    /// Pond areas of the dressed region.
    pub(in crate::game) fn ponds(&self) -> &[Rect] {
        self.active().map_or(&[], |sector| &sector.layout.water)
    }

    /// Signed distance to the nearest pond shore (negative inside the water).
    pub(in crate::game) fn pond_distance(&self, at: Vec2) -> f32 {
        self.ponds()
            .iter()
            .map(|water| world_layout::pond_signed_distance(*water, at))
            .fold(f32::MAX, f32::min)
    }

    /// The ground a foot meets at `at`, from the same layout that paints the terrain.
    pub(in crate::game) fn surface_at(&self, at: Vec2) -> Surface {
        let Some((sector, at)) = self.ground_at(at) else {
            return Surface::Grass;
        };
        let layout = &sector.layout;
        let shore = layout
            .water
            .iter()
            .map(|water| world_layout::pond_signed_distance(*water, at))
            .fold(f32::MAX, f32::min);
        if shore <= 0.0 {
            return Surface::Water;
        }
        if shore <= WET_MARGIN_M {
            return Surface::Mud;
        }
        let plaza = layout
            .plaza
            .is_some_and(|(center, radius)| at.distance(center) < radius - PLAZA_EDGE_M);
        let sand = layout
            .arena
            .as_ref()
            .is_some_and(|arena| arena.on_sand(at) || arena.ring(at, 0.0) > 0.5);
        if plaza || sand || layout.path_distance(at) < WORN_PATH_M {
            return Surface::Dirt;
        }
        Surface::Grass
    }
}

/// Rays travel no farther than the camera's far plane.
const MAX_RAY_M: f32 = 160.0;
/// Bisection rounds after a crossing is bracketed; the last bracket is under a millimetre.
const REFINE: usize = 14;

impl Dressing {
    /// The first point where `ray` meets the ground; the base plane before a region is dressed.
    pub(in crate::game) fn ray_hit(&self, ray: Ray3d) -> Option<Vec3> {
        let plane = || {
            ray.intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))
                .map(|t| ray.get_point(t))
        };
        if self.active().is_none() {
            return plane();
        }
        march(ray, |at| self.height_at(at).unwrap_or_default()).or_else(plane)
    }
}

/// The first crossing of a ray with a height field: steps that grow with distance, then
/// bisection. `None` when the ray starts below the ground or never meets it.
fn march(ray: Ray3d, height: impl Fn(Vec2) -> f32) -> Option<Vec3> {
    let above = |t: f32| {
        let point = ray.get_point(t);
        point.y - height(point.xz())
    };
    if above(0.0) <= 0.0 {
        return None;
    }
    let mut near = 0.0;
    while near < MAX_RAY_M {
        let far = near + 0.25 + near * 0.02;
        if above(far) <= 0.0 {
            let (mut lo, mut hi) = (near, far);
            for _ in 0..REFINE {
                let mid = (lo + hi) * 0.5;
                if above(mid) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Some(ray.get_point(hi));
        }
        near = far;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ray(origin: Vec3, toward: Vec3) -> Ray3d {
        Ray3d::new(origin, Dir3::new(toward - origin).unwrap())
    }

    /// LB-03: cursor and reticle rays land on the relief.
    #[test]
    fn a_flat_field_matches_the_plane_and_a_rise_stops_the_ray_earlier() {
        let view = ray(Vec3::new(0.0, 9.0, -12.0), Vec3::new(3.0, 0.0, 6.0));
        let flat = march(view, |_| 0.0).unwrap();
        assert!(flat.distance(Vec3::new(3.0, 0.0, 6.0)) < 0.002);
        // A gentle 1.2 m swell under the point: the hit rises onto it, short of the plane.
        let swell = |at: Vec2| 1.2 * (1.0 - (at.distance(Vec2::new(3.0, 6.0)) / 8.0).min(1.0));
        let hit = march(view, swell).unwrap();
        assert!((hit.y - swell(hit.xz())).abs() < 0.002);
        assert!(hit.distance(view.origin) < flat.distance(view.origin));
    }

    #[test]
    fn rays_from_below_or_into_the_sky_find_no_ground() {
        assert!(march(ray(Vec3::new(0.0, -1.0, 0.0), Vec3::X), |_| 0.0).is_none());
        assert!(
            march(
                ray(Vec3::new(0.0, 2.0, 0.0), Vec3::new(5.0, 3.0, 0.0)),
                |_| 0.0
            )
            .is_none()
        );
    }
}
