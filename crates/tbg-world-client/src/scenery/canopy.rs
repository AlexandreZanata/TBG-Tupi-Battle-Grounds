//! Camera Occlusion System V2 (ENV02): per-tree canopy groups clear the chase camera's view.
//!
//! Each placed plant with fadeable canopy owns one [`CanopyGroup`]: a canopy ellipsoid in
//! world space, an optional trunk capsule and the canopy primitives of every LOD level. Only
//! canopy primitives (secondary branches, twigs, foliage, as labelled by the asset) ever fade;
//! roots, trunks and structural branches always draw, and a trunk that truly blocks the view
//! pulls the camera in instead (see [`trunk_clearance`]). Groups fade independently, quickly
//! when they start blocking and smoothly when the view clears, with hysteresis against
//! oscillation. All LOD levels of a group share one fade level, so an LOD swap can never reset
//! it. Fading reuses a bounded palette of material variants shared by every tree; the shader
//! opens a dithered hole only around the rider on screen and only in front of the rider, so a
//! blocking crown keeps its silhouette and the shadow pass keeps the whole tree.

use super::wind::Foliage;
use bevy::{ecs::system::SystemParam, prelude::*};
use std::collections::HashMap;

/// Fade levels shared by every tree; a level change swaps a material handle, never an asset.
const LEVELS: f32 = 12.0;
/// Half-size of the corridor around the camera-to-rider segment: rider and mount width.
const CORRIDOR: Vec3 = Vec3::new(0.85, 0.55, 0.85);
/// A blocking crown must clear this much wider an envelope before it starts restoring.
const RELEASE_SCALE: f32 = 1.15;
/// A crown stays cleared at least this long after it last blocked (no flicker at edges).
const HOLD_S: f32 = 0.45;
const FADE_RATE: f32 = 15.0;
const RESTORE_RATE: f32 = 3.2;
/// Screen-space hole of a faded crown, in screen heights, centred slightly above the focus.
const HOLE_RADIUS: f32 = 0.20;
const HOLE_RISE: f32 = 0.05;
/// Crown fragments farther than the focus minus this margin are behind the rider.
const BEHIND_MARGIN_M: f32 = 0.8;

/// Thinner stems (horsetails, cycad shafts) never move the camera or carry a perch: a marsh of
/// them would make the chase camera pump in and out.
pub(crate) const MIN_BLOCKING_TRUNK_M: f32 = 0.08;

/// Canopy lower than this (grass, flowers, small ferns) owns no fade group. The chase camera
/// keeps a fixed offset, so the corridor's floor is 0.5 m up at the rider (on-foot focus
/// 1.05 m minus the corridor half-height) and rises 0.68 m per metre towards the camera:
/// knee-high cover touches it only within about half a metre of the rider, where it hides
/// nothing and the shader counts most of its fragments as behind the rider anyway.
pub(crate) const MIN_BLOCKING_CANOPY_M: f32 = 0.6;

/// Whether a plant's canopy (the model-space LOD0 canopy box `bounds`, placed by
/// `transform`) stands tall enough to block the chase camera's view of the rider.
pub(crate) fn may_block(bounds: (Vec3, Vec3), transform: &Transform) -> bool {
    bounds.1.y * transform.scale.y >= MIN_BLOCKING_CANOPY_M
}

/// A rigid trunk segment that the camera may not see through.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Trunk {
    pub(crate) base: Vec3,
    pub(crate) height: f32,
    pub(crate) radius: f32,
}

/// One plant instance: its canopy envelope, trunk and the canopy primitives of all LODs.
#[derive(Component)]
pub(crate) struct CanopyGroup {
    center: Vec3,
    inverse: Quat,
    semi_axes: Vec3,
    pub(crate) trunk: Option<Trunk>,
    members: Vec<(Entity, Handle<Foliage>)>,
    amount: f32,
    level: u8,
    blocked: bool,
    held_until: f32,
}

impl CanopyGroup {
    /// `bounds` is the model-space canopy box of LOD0, `transform` the placement.
    pub(crate) fn new(
        bounds: (Vec3, Vec3),
        transform: &Transform,
        trunk: Option<Trunk>,
        members: Vec<(Entity, Handle<Foliage>)>,
    ) -> Self {
        let (min, max) = bounds;
        let local_center = (min + max) * 0.5;
        // An ellipsoid inscribed in the box: crown corners are mostly air.
        let semi = (max - min) * 0.5 * 0.92 * transform.scale;
        Self {
            center: transform.transform_point(local_center),
            inverse: transform.rotation.inverse(),
            semi_axes: semi.max(Vec3::splat(0.2)),
            trunk,
            members,
            amount: 0.0,
            level: 0,
            blocked: false,
            held_until: f32::NEG_INFINITY,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn fade(&self) -> f32 {
        self.amount
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn members(&self) -> usize {
        self.members.len()
    }

    /// The top of a tree's crown, where a small bird may perch (ENV13). Plants without a
    /// trunk (ferns, cycads) offer none.
    pub(crate) fn perch(&self) -> Option<Vec3> {
        self.trunk?;
        Some(self.center + Vec3::Y * self.semi_axes.y * 0.82)
    }

    /// Whether the corridor from `camera` to `rider` passes through the canopy envelope.
    fn obstructs(&self, camera: Vec3, rider: Vec3, scale: f32) -> bool {
        let reach = self.semi_axes.max_element() * scale + CORRIDOR.max_element();
        if segment_distance(Vec3::ZERO, camera - self.center, rider - self.center) > reach {
            return false;
        }
        let envelope = self.semi_axes * scale + CORRIDOR;
        let local = |p: Vec3| (self.inverse * (p - self.center)) / envelope;
        segment_distance(Vec3::ZERO, local(camera), local(rider)) < 1.0
    }
}

/// Distance from `point` to the segment `a`-`b`.
fn segment_distance(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let axis = b - a;
    let t = ((point - a).dot(axis) / axis.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + axis * t).distance(point)
}

#[derive(Default)]
pub(crate) struct Palette {
    variants: HashMap<(AssetId<Foliage>, u8), Handle<Foliage>>,
    /// Focus depth bucket written into every variant, in metres.
    depth: u16,
}

#[derive(SystemParam)]
pub(crate) struct Canopies<'w, 's> {
    groups: Query<'w, 's, &'static mut CanopyGroup>,
    members: Query<'w, 's, &'static mut MeshMaterial3d<Foliage>>,
    materials: ResMut<'w, Assets<Foliage>>,
    palette: Local<'s, Palette>,
}

impl Canopies<'_, '_> {
    /// Advance every crown's fade for the corridor from `camera` to the rider's `target`.
    pub(crate) fn update(&mut self, camera: Vec3, target: Vec3, first: bool, now: f32, dt: f32) {
        self.track_depth(camera.distance(target));
        let fade = 1.0 - (-dt * FADE_RATE).exp();
        let restore = 1.0 - (-dt * RESTORE_RATE).exp();
        let Self {
            groups,
            members,
            materials,
            palette,
        } = self;
        for mut group in groups.iter_mut() {
            let scale = if group.blocked { RELEASE_SCALE } else { 1.0 };
            let hit = !first && group.obstructs(camera, target, scale);
            if hit {
                group.held_until = now + HOLD_S;
            }
            group.blocked = hit || now < group.held_until;
            if !group.blocked && group.amount == 0.0 {
                continue;
            }
            let (desired, gain) = if group.blocked {
                (1.0, fade)
            } else {
                (0.0, restore)
            };
            group.amount += (desired - group.amount) * gain;
            if (group.amount - desired).abs() < 0.006 {
                group.amount = desired;
            }
            let level = (group.amount * LEVELS).round() as u8;
            if level != group.level {
                group.level = level;
                for (entity, base) in &group.members {
                    if let Ok(mut handle) = members.get_mut(*entity)
                        && let Some(next) = variant(materials, palette, base, level)
                    {
                        handle.0 = next;
                    }
                }
            }
        }
    }

    /// Keep every variant's "behind the rider" depth in step with the chase distance.
    fn track_depth(&mut self, focus_distance: f32) {
        let bucket = (focus_distance - BEHIND_MARGIN_M).clamp(1.0, 60.0).round() as u16;
        if bucket == self.palette.depth {
            return;
        }
        self.palette.depth = bucket;
        for handle in self.palette.variants.values() {
            if let Some(mut material) = self.materials.get_mut(handle) {
                material.extension.camera_fade.y = f32::from(bucket);
            }
        }
    }
}

/// The shared variant of `base` at `level`; level 0 is the untouched base material.
fn variant(
    materials: &mut Assets<Foliage>,
    palette: &mut Palette,
    base: &Handle<Foliage>,
    level: u8,
) -> Option<Handle<Foliage>> {
    if level == 0 {
        return Some(base.clone());
    }
    let key = (base.id(), level);
    if let Some(handle) = palette.variants.get(&key) {
        return Some(handle.clone());
    }
    let mut material = materials.get(base)?.clone();
    material.extension.camera_fade = Vec4::new(
        f32::from(level) / LEVELS,
        f32::from(palette.depth.max(1)),
        HOLE_RADIUS,
        HOLE_RISE,
    );
    let handle = materials.add(material);
    palette.variants.insert(key, handle.clone());
    Some(handle)
}

/// The farthest the chase camera may sit from `focus` towards `camera` without a trunk
/// hiding the rider, or `None` when no trunk is in the way.
pub(crate) fn trunk_clearance<'a>(
    trunks: impl Iterator<Item = &'a Trunk>,
    focus: Vec3,
    camera: Vec3,
) -> Option<f32> {
    let (direction, length) = Dir3::new_and_length(camera - focus).ok()?;
    trunks
        .filter_map(|trunk| trunk_hit(trunk, focus, *direction, length))
        .min_by(f32::total_cmp)
}

fn trunk_hit(trunk: &Trunk, focus: Vec3, direction: Vec3, length: f32) -> Option<f32> {
    // The sight line is a thin ray; the margin covers the rider's head and shoulders.
    let radius = trunk.radius + 0.22;
    let origin = (focus - trunk.base).xz();
    let flat = direction.xz();
    let a = flat.length_squared();
    if a < 1e-6 || origin.length_squared() <= radius * radius {
        return None;
    }
    let b = origin.dot(flat);
    let c = origin.length_squared() - radius * radius;
    let disc = b * b - a * c;
    if disc < 0.0 {
        return None;
    }
    let distance = (-b - disc.sqrt()) / a;
    let height = focus.y + direction.y * distance - trunk.base.y;
    (distance > 0.0 && distance < length && (-0.3..=trunk.height).contains(&height))
        .then_some(distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crown(at: Vec3) -> CanopyGroup {
        CanopyGroup::new(
            (Vec3::new(-2.0, 4.0, -2.0), Vec3::new(2.0, 8.0, 2.0)),
            &Transform::from_translation(at),
            Some(Trunk {
                base: at,
                height: 4.5,
                radius: 0.3,
            }),
            Vec::new(),
        )
    }

    #[test]
    fn only_crowns_on_the_chase_corridor_fade_and_release_needs_a_wider_clearance() {
        // Chase camera 7.65 m up and 10.6 m behind a rider at the origin.
        let camera = Vec3::new(0.0, 8.3, 10.6);
        let rider = Vec3::new(0.0, 1.55, 0.0);
        // A crown halfway along the corridor blocks; one beside it or behind the rider does not.
        assert!(crown(Vec3::new(0.0, 0.0, 6.0)).obstructs(camera, rider, 1.0));
        assert!(!crown(Vec3::new(4.5, 0.0, 6.0)).obstructs(camera, rider, 1.0));
        assert!(!crown(Vec3::new(0.0, 0.0, -7.0)).obstructs(camera, rider, 1.0));
        // Hysteresis: a crown just outside the entry envelope still holds while released.
        let edge = crown(Vec3::new(2.8, 0.0, 6.0));
        assert!(!edge.obstructs(camera, rider, 1.0));
        assert!(edge.obstructs(camera, rider, RELEASE_SCALE));
    }

    #[test]
    fn knee_high_cover_owns_no_fade_group_and_taller_plants_do() {
        // Canopy boxes of the published grass (0.42 m) and reed (1.18 m) at their layout scales.
        let grass = (Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 0.42, 0.3));
        let reed = (Vec3::new(-0.2, 0.0, -0.2), Vec3::new(0.2, 1.18, 0.2));
        assert!(!may_block(grass, &Transform::from_scale(Vec3::splat(1.27))));
        assert!(may_block(reed, &Transform::from_scale(Vec3::splat(0.6))));
        // A knee-high plant reaches the corridor only at the rider's feet; a metre towards the
        // camera the corridor passes over it, while a 1.2 m plant there still blocks.
        let camera = Vec3::new(0.0, 8.3, 10.6);
        let on_foot = Vec3::new(0.0, 1.05, 0.0);
        let plant = |top: f32, z: f32| {
            CanopyGroup::new(
                (Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, top, 0.3)),
                &Transform::from_xyz(0.0, 0.0, z),
                None,
                Vec::new(),
            )
        };
        assert!(!plant(0.58, 1.0).obstructs(camera, on_foot, RELEASE_SCALE));
        assert!(!plant(0.58, 3.0).obstructs(camera, on_foot, RELEASE_SCALE));
        assert!(plant(1.2, 1.0).obstructs(camera, on_foot, 1.0));
    }

    #[test]
    fn a_trunk_between_camera_and_rider_pulls_the_camera_in_front_of_it() {
        let focus = Vec3::new(0.0, 0.65, 0.0);
        let camera = Vec3::new(0.0, 8.3, 10.6);
        let near = Trunk {
            base: Vec3::new(0.0, 0.0, 2.0),
            height: 5.0,
            radius: 0.35,
        };
        let distance = trunk_clearance([near].iter(), focus, camera).unwrap();
        assert!(distance > 1.5 && distance < 2.2, "{distance}");
        // A trunk beside the sight line, or one the line passes over, does not move the camera.
        let beside = Trunk {
            base: Vec3::new(1.6, 0.0, 3.0),
            ..near
        };
        let short = Trunk {
            base: Vec3::new(0.0, 0.0, 6.0),
            height: 1.2,
            ..near
        };
        assert!(trunk_clearance([beside, short].iter(), focus, camera).is_none());
    }
}
