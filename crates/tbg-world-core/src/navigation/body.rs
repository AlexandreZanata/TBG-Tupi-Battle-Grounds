//! Animal bodies as navigation obstacles (ADR-0025, ADR-0026): a box along
//! one of the eight facings. The server lets characters pass through
//! animals, so bodies only shape the routes a pilot plans.

use crate::Position;

/// Axis vectors are scaled to this length; diagonals use 707 per component.
const AXIS: i64 = 1_000;
const DIAGONAL: i64 = 707;

/// An oriented animal body.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Body {
    center: Position,
    half_length_cm: i32,
    half_width_cm: i32,
    /// Clockwise eighth turns from positive Z (C007).
    facing: u8,
}

impl Body {
    pub fn new(center: Position, half_length_cm: i32, half_width_cm: i32, facing: u8) -> Self {
        Self {
            center,
            half_length_cm: half_length_cm.max(0),
            half_width_cm: half_width_cm.max(0),
            facing: facing % 8,
        }
    }

    pub fn center(&self) -> Position {
        self.center
    }

    /// Whether a disc of `radius_cm` at `at` touches the body.
    pub fn touches(&self, at: Position, radius_cm: i32) -> bool {
        let (forward, side) = self.axes();
        let dx = i64::from(at.x_cm) - i64::from(self.center.x_cm);
        let dz = i64::from(at.z_cm) - i64::from(self.center.z_cm);
        let along = (dx * forward.0 + dz * forward.1) / AXIS;
        let across = (dx * side.0 + dz * side.1) / AXIS;
        let length = i64::from(self.half_length_cm);
        let width = i64::from(self.half_width_cm);
        let gap_along = along - along.clamp(-length, length);
        let gap_across = across - across.clamp(-width, width);
        let radius = i64::from(radius_cm.max(0));
        gap_along * gap_along + gap_across * gap_across <= radius * radius
    }

    /// The largest distance from the center to a corner, for cheap culling.
    pub fn reach_cm(&self) -> i32 {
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
}
