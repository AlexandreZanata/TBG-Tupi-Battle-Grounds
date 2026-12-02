//! Per-instance crown visibility against the local camera corridor, sharing quantized materials.

use super::wind::Foliage;
use bevy::{camera::primitives::Aabb, ecs::system::SystemParam, prelude::*};
use std::collections::HashMap;

#[derive(Component)]
pub(crate) struct Crown {
    base: Handle<Foliage>,
    amount: f32,
    level: u8,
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
        }
    }
}

fn obstructs(a: Vec3, b: Vec3) -> bool {
    // Both endpoints are in the unit crown ellipsoid. Restrict to the view segment.
    let axis = b - a;
    let t = (-a.dot(axis) / axis.length_squared().max(0.0001)).clamp(0., 1.);
    (a + axis * t).length_squared() < 1.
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
            &'static Aabb,
            &'static GlobalTransform,
            &'static mut MeshMaterial3d<Foliage>,
        ),
    >,
    materials: ResMut<'w, Assets<Foliage>>,
    palette: Local<'s, Palette>,
}
impl Canopies<'_, '_> {
    pub(crate) fn update(&mut self, start: Vec3, end: Vec3, first: bool, dt: f32) {
        let gain = 1. - (-dt * 12.).exp();
        for (mut crown, bounds, transform, mut handle) in &mut self.crowns {
            if crown.amount == 0.
                && (first || transform.translation().distance_squared(end) > 1200.)
            {
                continue;
            }
            let inv = transform.affine().inverse();
            let center: Vec3 = bounds.center.into();
            let radii = Vec3::from(bounds.half_extents).max(Vec3::splat(0.12)) + Vec3::splat(0.22);
            let local = |p| (inv.transform_point3(p) - center) / radii;
            let blocked = !first && obstructs(local(start), local(end));
            let desired = if blocked { 1. } else { 0. };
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
                    variant.extension.camera_fade.x = level as f32 * (0.89 / 12.);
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
    fn only_the_obstructing_part_of_the_sight_segment_counts() {
        assert!(obstructs(Vec3::new(-2., 0.8, 0.), Vec3::new(2., 0.8, 0.)));
        assert!(!obstructs(Vec3::new(-2., 1.4, 0.), Vec3::new(2., 1.4, 0.)));
        assert!(!obstructs(Vec3::new(-4., 0., 0.), Vec3::new(-2., 0., 0.)));
    }
}
