//! Ancestral Arena content: the competitive field, preparation points and bout tuning (ADR-0070).

use serde::Deserialize;

use crate::Position;

/// Duel lanes a field may declare; one bout uses one lane.
pub const MAX_DUEL_MARKS: usize = 4;
/// Preparation points: index 0 receives side A and free fighters from the west, 1 side B.
pub const PREPARATION_POINTS: usize = 2;

/// One authored point on the region plane, in centimetres.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ArenaPoint {
    pub(in crate::content) x_cm: i32,
    pub(in crate::content) z_cm: i32,
}

impl ArenaPoint {
    pub const fn position(self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }
}

/// The elliptical combat field. Inside it, and only between declared entrants, the arena
/// policy replaces the region's risk tier for player combat.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ArenaField {
    pub(in crate::content) center_x_cm: i32,
    pub(in crate::content) center_z_cm: i32,
    pub(in crate::content) radius_x_cm: i32,
    pub(in crate::content) radius_z_cm: i32,
}

impl ArenaField {
    pub const fn center(self) -> Position {
        Position::new(self.center_x_cm, self.center_z_cm)
    }

    pub const fn radii_cm(self) -> (i32, i32) {
        (self.radius_x_cm, self.radius_z_cm)
    }

    /// Whether `position` lies on the field (boundary included).
    pub fn contains(self, position: Position) -> bool {
        self.contains_with_margin(position, 0)
    }

    /// Whether `position` lies inside the field grown by `margin_cm` on both axes.
    pub fn contains_with_margin(self, position: Position, margin_cm: i32) -> bool {
        let rx = i128::from(self.radius_x_cm.saturating_add(margin_cm).max(1));
        let rz = i128::from(self.radius_z_cm.saturating_add(margin_cm).max(1));
        let dx = i128::from(position.x_cm) - i128::from(self.center_x_cm);
        let dz = i128::from(position.z_cm) - i128::from(self.center_z_cm);
        (dx * rz).pow(2) + (dz * rx).pow(2) <= (rx * rz).pow(2)
    }
}

/// The two start marks of one duel lane, facing each other across the sand.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DuelMarks {
    pub(in crate::content) a: ArenaPoint,
    pub(in crate::content) b: ArenaPoint,
}

impl DuelMarks {
    pub const fn sides(self) -> [Position; 2] {
        [self.a.position(), self.b.position()]
    }
}

/// Timing and size rules, in authoritative ticks (20 Hz). Proposed values (ADR-0070).
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct ArenaTuning {
    pub(in crate::content) countdown_ticks: u32,
    pub(in crate::content) bout_limit_ticks: u32,
    pub(in crate::content) rejoin_ticks: u32,
    pub(in crate::content) invite_ticks: u32,
    pub(in crate::content) clearance_ticks: u32,
    pub(in crate::content) entry_margin_cm: i32,
    pub(in crate::content) max_group_side: u8,
}

impl Default for ArenaTuning {
    fn default() -> Self {
        Self {
            countdown_ticks: 100,
            bout_limit_ticks: 3_600,
            rejoin_ticks: 200,
            invite_ticks: 600,
            clearance_ticks: 400,
            entry_margin_cm: 600,
            max_group_side: 5,
        }
    }
}

impl ArenaTuning {
    pub const fn countdown_ticks(self) -> u32 {
        self.countdown_ticks
    }
    pub const fn bout_limit_ticks(self) -> u32 {
        self.bout_limit_ticks
    }
    pub const fn rejoin_ticks(self) -> u32 {
        self.rejoin_ticks
    }
    pub const fn invite_ticks(self) -> u32 {
        self.invite_ticks
    }
    pub const fn clearance_ticks(self) -> u32 {
        self.clearance_ticks
    }
    pub const fn entry_margin_cm(self) -> i32 {
        self.entry_margin_cm
    }
    pub const fn max_group_side(self) -> u8 {
        self.max_group_side
    }
}

/// A region's competitive arena (ADR-0070).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ArenaDefinition {
    pub(in crate::content) field: ArenaField,
    pub(in crate::content) preparation: [ArenaPoint; PREPARATION_POINTS],
    pub(in crate::content) duel_marks: Vec<DuelMarks>,
    pub(in crate::content) team_marks: [ArenaPoint; 2],
    #[serde(default)]
    pub(in crate::content) tuning: ArenaTuning,
}

impl ArenaDefinition {
    pub const fn field(&self) -> ArenaField {
        self.field
    }

    pub fn preparation(&self, side: usize) -> Position {
        self.preparation[side.min(PREPARATION_POINTS - 1)].position()
    }

    /// The preparation point nearest to `from` (ties go to side A).
    pub fn nearest_preparation(&self, from: Position) -> Position {
        let distance = |p: Position| {
            let dx = i64::from(p.x_cm) - i64::from(from.x_cm);
            let dz = i64::from(p.z_cm) - i64::from(from.z_cm);
            dx * dx + dz * dz
        };
        let (a, b) = (self.preparation(0), self.preparation(1));
        if distance(b) < distance(a) { b } else { a }
    }

    pub fn duel_marks(&self) -> &[DuelMarks] {
        &self.duel_marks
    }

    pub fn team_mark(&self, side: usize) -> Position {
        self.team_marks[side.min(1)].position()
    }

    pub const fn tuning(&self) -> ArenaTuning {
        self.tuning
    }
}
