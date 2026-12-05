//! Living bodies as navigation obstacles (ADR-0025, ADR-0026, ADR-0044).
//!
//! A legacy body is a box along one of the eight facings that the server blocks
//! rigidly (MOTION08). Under Dynamic Body Contact a body carries its catalog contact
//! capsules and yields: the server pushes or slides past it, so the pilot prices it
//! as a cost instead of a wall and only static geometry stays rigid.

use crate::contact::{BodyShape, PlacedBody};
use crate::{Facing, Position};

/// Axis vectors are scaled to this length; diagonals use 707 per component.
const AXIS: i64 = 1_000;
const DIAGONAL: i64 = 707;

/// An oriented living body.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Body {
    center: Position,
    half_length_cm: i32,
    half_width_cm: i32,
    /// Clockwise eighth turns from positive Z (C007).
    facing: u8,
    /// The ADR-0044 contact volume, when the catalog defines one.
    capsules: Option<PlacedBody>,
}

impl Body {
    /// A rigid legacy box.
    pub fn new(center: Position, half_length_cm: i32, half_width_cm: i32, facing: u8) -> Self {
        Self {
            center,
            half_length_cm: half_length_cm.max(0),
            half_width_cm: half_width_cm.max(0),
            facing: facing % 8,
            capsules: None,
        }
    }

    /// A yielding body made of its catalog contact capsules.
    pub fn contact(shape: &BodyShape, center: Position, facing: Facing) -> Self {
        Self {
            center,
            half_length_cm: 0,
            half_width_cm: 0,
            facing: facing as u8,
            capsules: Some(shape.placed(center, facing)),
        }
    }

    pub fn center(&self) -> Position {
        self.center
    }

    /// The server resolves contact with this body: plan around it by cost only.
    pub fn yielding(&self) -> bool {
        self.capsules.is_some()
    }

    /// Whether a disc of `radius_cm` at `at` touches the body.
    pub fn touches(&self, at: Position, radius_cm: i32) -> bool {
        let radius = i64::from(radius_cm.max(0));
        if let Some(placed) = &self.capsules {
            let point = (i64::from(at.x_cm), i64::from(at.z_cm));
            return placed
                .segments()
                .iter()
                .any(|segment| segment.surface_distance(point) <= radius);
        }
        let (forward, side) = self.axes();
        let dx = i64::from(at.x_cm) - i64::from(self.center.x_cm);
        let dz = i64::from(at.z_cm) - i64::from(self.center.z_cm);
        let along = (dx * forward.0 + dz * forward.1) / AXIS;
        let across = (dx * side.0 + dz * side.1) / AXIS;
        let length = i64::from(self.half_length_cm);
        let width = i64::from(self.half_width_cm);
        let gap_along = along - along.clamp(-length, length);
        let gap_across = across - across.clamp(-width, width);
        gap_along * gap_along + gap_across * gap_across <= radius * radius
    }

    /// The largest distance from the center to the body's edge, for cheap culling.
    pub fn reach_cm(&self) -> i32 {
        if let Some(placed) = &self.capsules {
            let center = (i64::from(self.center.x_cm), i64::from(self.center.z_cm));
            let far = |p: (i64, i64)| ((p.0 - center.0).pow(2) + (p.1 - center.1).pow(2)).isqrt();
            return placed
                .segments()
                .iter()
                .map(|segment| far(segment.a).max(far(segment.b)) + segment.radius)
                .max()
                .unwrap_or(0) as i32;
        }
        let (length, width) = (
            i64::from(self.half_length_cm),
            i64::from(self.half_width_cm),
        );
        (length * length + width * width).isqrt() as i32
    }

    fn axes(&self) -> ((i64, i64), (i64, i64)) {
        let (x, z) = match self.facing {
            0 => (0, 1),
            1 => (1, 1),
            2 => (1, 0),
            3 => (1, -1),
            4 => (0, -1),
            5 => (-1, -1),
            6 => (-1, 0),
            _ => (-1, 1),
        };
        let scale = if x != 0 && z != 0 { DIAGONAL } else { AXIS };
        let forward = (x * scale, z * scale);
        (forward, (-forward.1, forward.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_body_blocks_along_its_facing_only() {
        // A 2 m long, 1 m wide body facing north-east.
        let body = Body::new(Position::new(0, 0), 100, 50, 1);
        assert!(body.touches(Position::new(60, 60), 10));
        assert!(!body.touches(Position::new(80, -80), 10));
        assert!(body.touches(Position::new(0, 0), 0));
    }

    #[test]
    fn a_contact_body_follows_its_capsules_and_yields() {
        use crate::contact::Capsule;
        let shape = BodyShape::new(&[Capsule {
            radius_cm: 30,
            from_cm: -60,
            to_cm: 90,
        }])
        .unwrap();
        let body = Body::contact(&shape, Position::new(0, 0), Facing::North);
        assert!(body.yielding());
        assert!(body.touches(Position::new(0, 125), 5));
        assert!(!body.touches(Position::new(40, 0), 5));
        assert_eq!(body.reach_cm(), 120);
    }
}
