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

    pub(super) fn intersects_segment(self, from: Position, to: Position) -> bool {
        if self.contains(from) || self.contains(to) {
            return true;
        }
        let min = self.min();
        let max = self.max();
        let northeast = Position::new(max.x_cm, min.z_cm);
        let southwest = Position::new(min.x_cm, max.z_cm);
        [
            (min, northeast),
            (northeast, max),
            (max, southwest),
            (southwest, min),
        ]
        .into_iter()
        .any(|(a, b)| {
            Area::swept(from, to, 0).intersects(Area::swept(a, b, 0))
                && orientation(from, to, a) * orientation(from, to, b) <= 0
                && orientation(a, b, from) * orientation(a, b, to) <= 0
        })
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

/// Orientation sign only. Widen both axis differences before multiplying.
fn orientation(a: Position, b: Position, c: Position) -> i128 {
    let ab_x = i128::from(b.x_cm) - i128::from(a.x_cm);
    let ab_z = i128::from(b.z_cm) - i128::from(a.z_cm);
    let ac_x = i128::from(c.x_cm) - i128::from(a.x_cm);
    let ac_z = i128::from(c.z_cm) - i128::from(a.z_cm);
    (ab_x * ac_z - ab_z * ac_x).signum()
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
