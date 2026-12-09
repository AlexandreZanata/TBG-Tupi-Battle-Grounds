//! The body a view ray selects: a bounding sphere per visible avatar, then the anatomical lobes
//! of the few it crosses, placed by the pose the renderer presents. Direct hits beat near
//! misses, the nearest surface wins, and buildings hide what stands behind them.
//!
//! Selection only: these volumes are neither colliders nor combat hitboxes. Reach, damage and
//! line of sight stay with the authority, which validates every intention.

mod lobe;
mod ray;
mod rig;

use bevy::{ecs::system::SystemParam, prelude::*};
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

pub(in crate::game) use rig::{FittedMeshes, PickRig, build, invalidate};

use super::{lifetime, position};
use crate::game::{
    GameCatalog, GameFrame, RenderEntity, avatar::AvatarTarget, catalog, sync::huntable_life,
    titans::Titan, world_dressing::Dressing,
};

/// Screen allowance around a body under the cursor, in logical pixels.
const CURSOR_TOLERANCE_PX: f32 = 6.0;
/// The first-person reticle is a fixed point the whole view must move to: a wider allowance.
const RETICLE_TOLERANCE_PX: f32 = 12.0;
/// Bodies this close to the eye are the viewer's own surroundings, never a selection.
const MIN_DEPTH_M: f32 = 0.3;
/// Room a bound leaves for poses beyond the one it was measured in (a raised neck, a swung tail).
const BOUND_SLACK: f32 = 1.3;
const BOUND_PAD_M: f32 = 0.25;
/// Walls a ray cannot cross: from below the ground to this height above it at the building.
const WALL_HEIGHT_M: f32 = 3.0;

/// The selected lifetime, and whether it is a creature (target) or a player (follow).
pub(in crate::game) type Picked = ((u64, u64), bool);

#[derive(Clone, Copy, PartialEq, Debug)]
struct Hit {
    depth: f32,
    /// The ray crosses the volume itself, not only its tolerance margin.
    direct: bool,
}

impl Hit {
    /// A direct hit beats a near miss; between equals the nearer surface wins.
    fn beats(self, other: Self) -> bool {
        (self.direct && !other.direct) || (self.direct == other.direct && self.depth < other.depth)
    }

    fn nearest(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (Some(a), Some(b)) => Some(if b.beats(a) { b } else { a }),
            (a, b) => a.or(b),
        }
    }
}

#[derive(SystemParam)]
pub(in crate::game) struct Picker<'w, 's> {
    frame: Res<'w, GameFrame>,
    catalog: Res<'w, GameCatalog>,
    dressing: Res<'w, Dressing>,
    avatars: Query<
        'w,
        's,
        (
            &'static AvatarTarget,
            &'static GlobalTransform,
            &'static InheritedVisibility,
            Option<&'static PickRig>,
        ),
    >,
    nodes: Query<'w, 's, &'static GlobalTransform>,
}

impl Picker<'_, '_> {
    /// The dressed ground the picking rays land on.
    pub(in crate::game) fn ground(&self) -> &Dressing {
        &self.dressing
    }

    /// The live body under the cursor in the third-person view, other than the local character.
    pub(in crate::game) fn under_cursor(
        &self,
        camera: &Camera,
        eye: &GlobalTransform,
        cursor: Vec2,
    ) -> Option<Picked> {
        let ray = camera.viewport_to_world(eye, cursor).ok()?;
        self.along(&ray, pixel_slope(camera, eye, cursor, CURSOR_TOLERANCE_PX))
    }

    /// The live body the first-person reticle covers.
    pub(in crate::game) fn under_reticle(
        &self,
        camera: &Camera,
        eye: &GlobalTransform,
        center: Vec2,
    ) -> Option<Picked> {
        let ray = camera.viewport_to_world(eye, center).ok()?;
        self.along(&ray, pixel_slope(camera, eye, center, RETICLE_TOLERANCE_PX))
    }

    fn along(&self, ray: &Ray3d, slope: f32) -> Option<Picked> {
        let wall = self.first_wall(ray);
        let mut best: Option<(Picked, Hit)> = None;
        for (target, placed, visible, rig) in &self.avatars {
            if !visible.get()
                || target.local
                || matches!(target.life, EntityLife::Defeated | EntityLife::Parked)
                || !near_bound(ray, slope, placed, rig)
            {
                continue;
            }
            // Live bodies, and a passive animal fleeing home, which may still be hunted.
            let Some(entity) = self.frame.entities.iter().find(|e| {
                lifetime(e) == target.key
                    && !e.local
                    && huntable_life(&self.catalog.0, e.content_ref, e.life)
            }) else {
                continue;
            };
            let Some(definition) = self.catalog.0.definition_id(entity.content_ref) else {
                continue;
            };
            let Some(hit) = self.body_hit(ray, slope, placed, rig, definition.key, entity) else {
                continue;
            };
            if hit.depth < MIN_DEPTH_M || hit.depth > wall {
                continue;
            }
            if best.is_none_or(|(_, held)| hit.beats(held)) {
                let creature = definition.kind == DefinitionKind::Creature;
                best = Some(((target.key, creature), hit));
            }
        }
        best.map(|(picked, _)| picked)
    }

    fn body_hit(
        &self,
        ray: &Ray3d,
        slope: f32,
        placed: &GlobalTransform,
        rig: Option<&PickRig>,
        key: &str,
        entity: &RenderEntity,
    ) -> Option<Hit> {
        let anatomy = match rig.filter(|rig| !rig.lobes.is_empty()) {
            Some(rig) => self.lobes_hit(ray, slope, rig),
            None => footprint_hit(&self.catalog, key, entity, &self.dressing, ray, slope),
        };
        // The colossal families keep their authored torso volume besides their anatomy.
        let torso = Titan::for_key(key).and_then(|titan| {
            let forward = placed.affine().transform_vector3(Vec3::Z);
            titan
                .pick(
                    ray,
                    placed.translation(),
                    forward.x.atan2(forward.z),
                    scale_of(placed),
                )
                .map(|depth| Hit {
                    depth,
                    direct: true,
                })
        });
        Hit::nearest(anatomy, torso)
    }

    fn lobes_hit(&self, ray: &Ray3d, slope: f32, rig: &PickRig) -> Option<Hit> {
        let mut best = None;
        for (node, lobe) in &rig.lobes {
            let Ok(joint) = self.nodes.get(*node) else {
                continue;
            };
            let placed = joint.affine() * *lobe;
            let hit = match lobe::entry(placed, ray, 0.0) {
                Some(depth) => Some(Hit {
                    depth,
                    direct: true,
                }),
                None => {
                    let ahead = (Vec3::from(placed.translation) - ray.origin)
                        .dot(*ray.direction)
                        .max(0.0);
                    lobe::entry(placed, ray, ahead * slope).map(|depth| Hit {
                        depth,
                        direct: false,
                    })
                }
            };
            best = Hit::nearest(best, hit);
        }
        best
    }

    /// Depth where the ray first enters a building's walls.
    fn first_wall(&self, ray: &Ray3d) -> f32 {
        self.dressing
            .buildings()
            .iter()
            .filter_map(|area| {
                let base = self.dressing.height_at(area.center()).unwrap_or(0.0);
                ray::box_entry(
                    ray,
                    Vec3::new(area.min.x, base - 0.5, area.min.y),
                    Vec3::new(area.max.x, base + WALL_HEIGHT_M, area.max.y),
                )
            })
            .fold(f32::INFINITY, f32::min)
    }
}

/// Uniform scale of a placed avatar.
fn scale_of(placed: &GlobalTransform) -> f32 {
    placed.affine().matrix3.x_axis.length()
}

/// Whether the ray (with its tolerance) passes the avatar's bound; an avatar whose model is not
/// measured yet always goes on to its footprint test.
fn near_bound(ray: &Ray3d, slope: f32, placed: &GlobalTransform, rig: Option<&PickRig>) -> bool {
    let Some((center, radius)) = rig.map(|rig| rig.bound).filter(|(_, radius)| *radius > 0.0)
    else {
        return true;
    };
    let center = placed.transform_point(center);
    let radius = radius * scale_of(placed) * BOUND_SLACK + BOUND_PAD_M;
    let ahead = (center - ray.origin).dot(*ray.direction).max(0.0);
    ray::sphere_entry(ray, center, radius + ahead * slope).is_some()
}

/// The screen allowance as world spread per meter of depth: `pixels` logical pixels at `at`,
/// so it stays the same on screen at any distance, resolution, scale factor or render scale.
fn pixel_slope(camera: &Camera, eye: &GlobalTransform, at: Vec2, pixels: f32) -> f32 {
    match (
        camera.viewport_to_world(eye, at),
        camera.viewport_to_world(eye, at + Vec2::new(pixels, 0.0)),
    ) {
        (Ok(a), Ok(b)) => a.direction.cross(*b.direction).length(),
        _ => 0.0,
    }
}

/// Until its model is measured, a body is its catalog footprint as a capsule: a creature lies
/// along its facing, a rider stands upright.
fn footprint_hit(
    catalog: &GameCatalog,
    key: &str,
    entity: &RenderEntity,
    ground: &Dressing,
    ray: &Ray3d,
    slope: f32,
) -> Option<Hit> {
    let scale = catalog::presentation_scale(&catalog.0, entity.content_ref);
    let root = ground.lift(position(entity));
    let (a, b, radius) = match catalog.0.species(key) {
        Some((_, species)) => {
            let half_width = (species.body_half_width_cm() as f32 / 100.).max(0.15) * scale;
            let half_length = (species.body_half_length_cm() as f32 / 100.).max(0.2) * scale;
            let axis = Quat::from_rotation_y(entity.facing_radians) * Vec3::Z;
            let center = root + Vec3::Y * half_width * 1.1;
            let reach = (half_length - half_width).max(0.);
            (center - axis * reach, center + axis * reach, half_width)
        }
        None => (
            root + Vec3::Y * 0.25 * scale,
            root + Vec3::Y * 1.05 * scale,
            0.5 * scale,
        ),
    };
    let (gap, depth) = ray::to_segment(ray, a, b);
    if gap <= radius {
        Some(Hit {
            depth,
            direct: true,
        })
    } else {
        (gap <= radius + depth * slope).then_some(Hit {
            depth,
            direct: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direct_hit_behind_beats_a_near_miss_in_front_and_the_nearer_direct_hit_wins() {
        let far = Hit {
            depth: 20.,
            direct: true,
        };
        let near_miss = Hit {
            depth: 8.,
            direct: false,
        };
        let near = Hit {
            depth: 9.,
            direct: true,
        };
        assert!(far.beats(near_miss));
        assert!(!near_miss.beats(far));
        assert!(near.beats(far));
        assert_eq!(Hit::nearest(Some(near_miss), Some(far)), Some(far));
    }
}
