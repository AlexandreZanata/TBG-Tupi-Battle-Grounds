//! The coliseum floor of an arena region (ADR-0068 §7, ADR-0070): packed sand over the combat
//! field and its walkway, a faint tread along the duel lanes, trodden earth under the stands, and
//! a plant-free footprint over the whole coliseum (stands, podium walk and gate passages). The
//! ground splat, the painted fallback, footstep surfaces, the relief and every planting pass read
//! it; the authority does not.

use bevy::prelude::*;
use tbg_world_core::content::RegionDefinition;

use super::{
    Layout,
    geometry::{CM, meters, segment_distance, smoothstep},
};
use crate::game::landscape::Flat;

/// The kit's walkway around the field (`ancestral_arena/plan.py`: WALKWAY = FIELD + 4 m).
pub(super) const WALKWAY_M: f32 = 4.0;
/// Stands, podium walk and gate passages beyond the walkway (`plan.py` RING_DEPTH).
pub(super) const RING_DEPTH_M: f32 = 9.5;
/// Width of the sand's soft edge against the walkway paving.
const SAND_EDGE_M: f32 = 1.2;
/// Added to the lane distance so the duel tread stays faint beside a real route's.
const LANE_FAINT_M: f32 = 0.55;

#[derive(Clone, Debug)]
pub(in crate::game) struct ArenaFloor {
    center: Vec2,
    /// Semi-axes of the combat field, metres.
    field: Vec2,
    /// Start marks of every duel lane.
    lanes: Vec<(Vec2, Vec2)>,
}

impl ArenaFloor {
    pub(super) fn of(region: &RegionDefinition) -> Option<Self> {
        let arena = region.arena()?;
        let field = arena.field();
        let (rx, rz) = field.radii_cm();
        Some(Self {
            center: meters(field.center()),
            field: Vec2::new(rx as f32, rz as f32) * CM,
            lanes: arena
                .duel_marks()
                .iter()
                .map(|marks| {
                    let [a, b] = marks.sides();
                    (meters(a), meters(b))
                })
                .collect(),
        })
    }

    /// Distance in metres outside the field ellipse grown by `grow` (negative inside), measured
    /// along the ray from the centre: exact on the axes, close enough for soft edges elsewhere.
    fn outside(&self, at: Vec2, grow: f32) -> f32 {
        let offset = at - self.center;
        let reach = (offset / (self.field + Vec2::splat(grow))).length();
        if reach <= f32::EPSILON {
            return -(self.field.min_element() + grow);
        }
        offset.length() * (1.0 - 1.0 / reach)
    }

    /// Packed-sand weight: 1 over the field and walkway, fading over a ragged edge.
    pub(in crate::game) fn sand(&self, at: Vec2, ragged: f32) -> f32 {
        1.0 - smoothstep(
            -SAND_EDGE_M,
            0.0,
            self.outside(at, WALKWAY_M) + ragged * 0.5,
        )
    }

    /// Whether `at` treads the sand (footsteps, the painted fallback).
    pub(in crate::game) fn on_sand(&self, at: Vec2) -> bool {
        self.outside(at, WALKWAY_M) < -SAND_EDGE_M * 0.5
    }

    /// Trodden earth under the stands, podium walk and gate passages: 1 between the sand and
    /// the outer wall, fading just inside the wall; no turf grows inside a coliseum.
    pub(in crate::game) fn ring(&self, at: Vec2, ragged: f32) -> f32 {
        let inside = 1.0
            - smoothstep(
                -SAND_EDGE_M,
                0.0,
                self.outside(at, WALKWAY_M + RING_DEPTH_M) + ragged * 0.5,
            );
        inside * (1.0 - self.sand(at, ragged))
    }

    /// Whether `at` lies inside the coliseum's outer wall, grown by `margin`.
    pub(super) fn within(&self, at: Vec2, margin: f32) -> bool {
        self.outside(at, WALKWAY_M + RING_DEPTH_M + margin) <= 0.0
    }

    /// Distance from the nearest duel lane, for the trodden tread; far away off the sand.
    pub(in crate::game) fn lane_wear(&self, at: Vec2) -> f32 {
        if !self.on_sand(at) {
            return f32::MAX;
        }
        self.lanes
            .iter()
            .map(|&(a, b)| segment_distance(at, a, b))
            .fold(f32::MAX, f32::min)
            + LANE_FAINT_M
    }

    /// The level floor under the whole coliseum, a metre past its outer wall.
    pub(super) fn flat(&self) -> Flat {
        Flat::Ellipse {
            center: self.center,
            radii: self.field + Vec2::splat(WALKWAY_M + RING_DEPTH_M + 1.0),
        }
    }
}

/// Lift every natural placement from `first` on (plants, tufts, landmarks, boulders) and every
/// micro-habitat off the coliseum: only its architecture stands inside the outer wall.
pub(super) fn clear(layout: &mut Layout, first: usize) {
    let Some(arena) = layout.arena.clone() else {
        return;
    };
    let mut index = 0;
    layout.placements.retain(|placement| {
        index += 1;
        let at = placement.transform.translation;
        index <= first || !arena.within(Vec2::new(at.x, at.z), 0.0)
    });
    layout
        .micro
        .retain(|micro| !arena.within(micro.center, micro.radius));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> ArenaFloor {
        ArenaFloor {
            center: Vec2::new(0.0, 4.0),
            field: Vec2::new(44.0, 36.0),
            lanes: vec![(Vec2::new(-10.0, 4.0), Vec2::new(10.0, 4.0))],
        }
    }

    /// LB-05: the sand covers the field and walkway (48 x 40 m), the footprint ends at the outer
    /// wall (57.5 x 49.5 m), and the coliseum is one level flat.
    #[test]
    fn sand_and_footprint_follow_the_kit_ellipses() {
        let arena = field();
        assert_eq!(arena.sand(Vec2::new(0.0, 4.0), 0.0), 1.0);
        assert_eq!(arena.sand(Vec2::new(46.0, 4.0), 0.0), 1.0);
        assert_eq!(arena.sand(Vec2::new(0.0, 4.0 - 38.5), 0.0), 1.0);
        assert_eq!(arena.sand(Vec2::new(48.5, 4.0), 0.0), 0.0);
        assert!(arena.on_sand(Vec2::new(0.0, 43.0)));
        assert!(!arena.on_sand(Vec2::new(0.0, 45.0)));
        assert!(
            arena.within(Vec2::new(-52.0, 4.0), 0.0),
            "west hall gate passage"
        );
        assert!(arena.within(Vec2::new(57.0, 4.0), 0.0));
        assert!(!arena.within(Vec2::new(58.0, 4.0), 0.0));
        assert!(!arena.within(Vec2::new(0.0, 4.0 + 50.0), 0.0));
        assert_eq!(
            arena.ring(Vec2::new(-52.0, 4.0), 0.0),
            1.0,
            "earth under the stands"
        );
        assert_eq!(arena.ring(Vec2::new(0.0, 4.0), 0.0), 0.0, "sand, not earth");
        assert_eq!(
            arena.ring(Vec2::new(-58.5, 4.0), 0.0),
            0.0,
            "turf past the wall"
        );
        let Flat::Ellipse { radii, .. } = arena.flat() else {
            panic!("the coliseum floor is an ellipse");
        };
        assert_eq!(radii, Vec2::new(58.5, 50.5));
    }

    #[test]
    fn the_duel_tread_is_faint_and_only_on_the_sand() {
        let arena = field();
        assert_eq!(arena.lane_wear(Vec2::new(0.0, 4.0)), LANE_FAINT_M);
        assert!((arena.lane_wear(Vec2::new(0.0, 6.0)) - (2.0 + LANE_FAINT_M)).abs() < 1e-5);
        assert_eq!(arena.lane_wear(Vec2::new(53.0, 4.0)), f32::MAX);
    }
}
