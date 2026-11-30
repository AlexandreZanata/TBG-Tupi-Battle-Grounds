//! Integer region geometry shared by catalog validation and movement.

use serde::Deserialize;

use crate::Position;

/// A closed rectangle on the authoritative X/Z plane, in centimeters.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    min_x_cm: i32,
    min_z_cm: i32,
    max_x_cm: i32,
    max_z_cm: i32,
}

impl Bounds {
    pub fn min(self) -> Position {
        Position::new(self.min_x_cm, self.min_z_cm)
    }

    pub fn max(self) -> Position {
        Position::new(self.max_x_cm, self.max_z_cm)
    }

    pub fn contains(self, position: Position) -> bool {
        self.wide().contains(Area::swept(position, position, 0))
    }

    pub(super) fn center(self) -> Position {
        fn midpoint(a: i32, b: i32) -> i32 {
            // The midpoint lies between two i32 endpoints.
            (i64::from(a) + i64::from(b)).div_euclid(2) as i32
        }
        Position::new(
            midpoint(self.min_x_cm, self.max_x_cm),
            midpoint(self.min_z_cm, self.max_z_cm),
        )
    }

    pub(super) fn is_ordered(self) -> bool {
        self.min_x_cm < self.max_x_cm && self.min_z_cm < self.max_z_cm
    }

    pub(super) fn wide(self) -> Area {
        Area::swept(self.min(), self.max(), 0)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Area {
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
}

impl Area {
    pub(super) fn swept(start: Position, end: Position, half_extent_cm: i32) -> Self {
        let area = Self {
            min_x: i64::from(start.x_cm.min(end.x_cm)),
            min_z: i64::from(start.z_cm.min(end.z_cm)),
            max_x: i64::from(start.x_cm.max(end.x_cm)),
            max_z: i64::from(start.z_cm.max(end.z_cm)),
        };
        area.expanded(half_extent_cm)
    }

    pub(super) fn expanded(self, margin_cm: i32) -> Self {
        // All coordinates and the finite number of applied margins originate as i32.
        let margin = i64::from(margin_cm);
        Self {
            min_x: self.min_x - margin,
            min_z: self.min_z - margin,
            max_x: self.max_x + margin,
            max_z: self.max_z + margin,
        }
    }

    pub(super) fn contains(self, other: Self) -> bool {
        self.min_x <= other.min_x
            && self.min_z <= other.min_z
            && other.max_x <= self.max_x
            && other.max_z <= self.max_z
    }

    pub(super) fn intersects(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.min_z <= other.max_z
            && other.min_x <= self.max_x
            && other.min_z <= self.max_z
    }
}
