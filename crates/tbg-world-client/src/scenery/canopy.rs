//! Per-instance visibility of foliage and branches between the chase camera and its rider.

use super::wind::Foliage;
use bevy::{
    camera::primitives::Aabb,
    ecs::system::SystemParam,
    math::Vec3A,
    prelude::*,
    shape::{Aabb3d, RayCast3d},
};
use std::collections::HashMap;

#[derive(Component)]
pub(crate) struct Crown {
    base: Handle<Foliage>,
    amount: f32,
    level: u8,
    bounds: Option<Aabb3d>,
}
impl Crown {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn fade(&self) -> f32 {
        self.amount
    }
    pub(crate) fn new(base: Handle<Foliage>) -> Self {
        Self {
            base,
            amount: 0.,
            level: 0,
            bounds: None,
        }
    }
}

/// Width covers the rider and mount even when their centreline misses the edge of a frond.
const CLEARANCE: Vec3A = Vec3A::new(1.45, 0.75, 1.45);

fn camera_segment(camera: Vec3, rider: Vec3) -> Option<RayCast3d> {
    let (direction, distance) = Dir3::new_and_length(rider - camera).ok()?;
    Some(RayCast3d::new(camera, direction, distance))
}

fn cover_bounds(bounds: &Aabb, transform: &GlobalTransform) -> Aabb3d {
    let world = transform.affine();
    let center = world.transform_point3a(bounds.center);
    let extent = world.matrix3.abs() * bounds.half_extents + CLEARANCE;
    Aabb3d::new(center, extent)
}

#[derive(Default)]
pub(crate) struct Palette(HashMap<(AssetId<Foliage>, u8), Handle<Foliage>>);
#[derive(SystemParam)]
pub(crate) struct Canopies<'w, 's> {
    crowns: Query<
        'w,
        's,
        (
            &'static mut Crown,
            Ref<'static, Aabb>,
            Ref<'static, GlobalTransform>,
            &'static mut MeshMaterial3d<Foliage>,
        ),
    >,
    materials: ResMut<'w, Assets<Foliage>>,
    palette: Local<'s, Palette>,
}
impl Canopies<'_, '_> {
    pub(crate) fn update(&mut self, start: Vec3, end: Vec3, first: bool, dt: f32) {
        let ray = (!first).then(|| camera_segment(start, end)).flatten();
        let clear = 1. - (-dt * 28.).exp();
        let restore = 1. - (-dt * 8.).exp();
        for (mut crown, bounds, transform, mut handle) in &mut self.crowns {
            if crown.bounds.is_none() || bounds.is_changed() || transform.is_changed() {
                crown.bounds = Some(cover_bounds(&bounds, &transform));
            }
            let blocked = ray
                .as_ref()
                .zip(crown.bounds.as_ref())
                .is_some_and(|(ray, aabb)| ray.aabb_intersection_at(aabb).is_some());
            if !blocked && crown.amount == 0. {
                continue;
            }
            let desired = if blocked { 1. } else { 0. };
            let gain = if blocked { clear } else { restore };
            crown.amount += (desired - crown.amount) * gain;
            if (crown.amount - desired).abs() < 0.006 {
                crown.amount = desired
            }
            let level = (crown.amount * 12.).round() as u8;
            if level == crown.level {
                continue;
            }
            let next = if level == 0 {
                crown.base.clone()
            } else {
                let key = (crown.base.id(), level);
                if let Some(h) = self.palette.0.get(&key) {
                    h.clone()
                } else {
                    let Some(mut variant) = self.materials.get(&crown.base).cloned() else {
                        continue;
                    };
                    variant.extension.camera_fade.x = f32::from(level) / 12.;
                    let h = self.materials.add(variant);
                    self.palette.0.insert(key, h.clone());
                    h
                }
            };
            handle.0 = next;
            crown.level = level;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chase_corridor_clears_camera_edges_and_stops_at_the_rider() {
        let ray = camera_segment(Vec3::new(0., 5., 10.), Vec3::ZERO).unwrap();
        let crown = Aabb::from_min_max(Vec3::splat(-0.5), Vec3::splat(0.5));
        let hits = |x, y, z| {
            let bounds = cover_bounds(
                &crown,
                &GlobalTransform::from_translation(Vec3::new(x, y, z)),
            );
            ray.aabb_intersection_at(&bounds).is_some()
        };
        assert!(hits(1.5, 2.5, 5.));
        assert!(hits(0., 5., 10.));
        assert!(!hits(3.2, 2.5, 5.));
        assert!(!hits(0., -2.5, -5.));
    }
}
