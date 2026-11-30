//! Fixed-step integer movement shared by simulation and local prediction.

use crate::content::RegionDefinition;

pub const TICKS_PER_SECOND: u32 = 20;
pub const TICK_DURATION_MS: u32 = 50;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    pub x_cm: i32,
    pub z_cm: i32,
}

impl Position {
    pub const fn new(x_cm: i32, z_cm: i32) -> Self {
        Self { x_cm, z_cm }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Direction {
    x: i8,
    z: i8,
}

impl Direction {
    pub const NEUTRAL: Self = Self { x: 0, z: 0 };

    pub fn new(x: i8, z: i8) -> Option<Self> {
        ((-1..=1).contains(&x) && (-1..=1).contains(&z)).then_some(Self { x, z })
    }
}

/// Facing uses clockwise eighth turns beginning at positive Z (C007).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Facing {
    North = 0,
    NorthEast = 1,
    East = 2,
    SouthEast = 3,
    South = 4,
    SouthWest = 5,
    West = 6,
    NorthWest = 7,
}

impl Facing {
    pub(crate) fn from_displacement(x: i64, z: i64) -> Option<Self> {
        match (x.signum(), z.signum()) {
            (0, 1) => Some(Self::North),
            (1, 1) => Some(Self::NorthEast),
            (1, 0) => Some(Self::East),
            (1, -1) => Some(Self::SouthEast),
            (0, -1) => Some(Self::South),
            (-1, -1) => Some(Self::SouthWest),
            (-1, 0) => Some(Self::West),
            (-1, 1) => Some(Self::NorthWest),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MoveProfile {
    step_cm: u32,
    half_extent_cm: i32,
}

impl MoveProfile {
    pub fn new(step_cm: i32, half_extent_cm: i32) -> Option<Self> {
        let step_cm = u32::try_from(step_cm).ok()?;
        ((2..=100).contains(&step_cm) && (1..=200).contains(&half_extent_cm)).then_some(Self {
            step_cm,
            half_extent_cm,
        })
    }

    pub const fn half_extent_cm(self) -> i32 {
        self.half_extent_cm
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MovePose {
    pub position: Position,
    pub facing: Facing,
}

/// Integrates one fixed step using the same static sweep for owners and clients.
pub fn step_movement(
    region: &RegionDefinition,
    pose: MovePose,
    profile: MoveProfile,
    direction: Direction,
) -> MovePose {
    step_movement_with(pose, profile, direction, |from, to, half_extent| {
        region.sweep_axis(from, to, half_extent)
    })
}

/// Apply the fixed integer step against a caller's offline test geometry.
pub fn step_movement_with(
    pose: MovePose,
    profile: MoveProfile,
    direction: Direction,
    can_sweep: impl FnMut(Position, Position, i32) -> bool,
) -> MovePose {
    let (x_step, z_step) = movement_offsets(profile, direction);
    integrate_offsets(pose, profile, x_step, z_step, can_sweep)
}

pub(crate) fn steer_to(
    region: &RegionDefinition,
    pose: MovePose,
    profile: MoveProfile,
    target: Position,
) -> MovePose {
    let dx = i64::from(target.x_cm) - i64::from(pose.position.x_cm);
    let dz = i64::from(target.z_cm) - i64::from(pose.position.z_cm);
    let direction = Direction {
        x: dx.signum() as i8,
        z: dz.signum() as i8,
    };
    let (x_step, z_step) = movement_offsets(profile, direction);
    let clip =
        |step: i32, remaining: i64| i64::from(step).clamp(-remaining.abs(), remaining.abs()) as i32;
    integrate_offsets(
        pose,
        profile,
        clip(x_step, dx),
        clip(z_step, dz),
        |from, to, half_extent| region.sweep_axis(from, to, half_extent),
    )
}

fn movement_offsets(profile: MoveProfile, direction: Direction) -> (i32, i32) {
    let magnitude = if direction.x != 0 && direction.z != 0 {
        (profile.step_cm * profile.step_cm / 2).isqrt()
    } else {
        profile.step_cm
    } as i32;
    (
        magnitude * i32::from(direction.x),
        magnitude * i32::from(direction.z),
    )
}

fn integrate_offsets(
    pose: MovePose,
    profile: MoveProfile,
    x_step: i32,
    z_step: i32,
    mut can_sweep: impl FnMut(Position, Position, i32) -> bool,
) -> MovePose {
    let original = pose.position;
    let after_x = original
        .x_cm
        .checked_add(x_step)
        .map(|x| Position::new(x, original.z_cm))
        .filter(|candidate| can_sweep(original, *candidate, profile.half_extent_cm))
        .unwrap_or(original);
    let position = after_x
        .z_cm
        .checked_add(z_step)
        .map(|z| Position::new(after_x.x_cm, z))
        .filter(|candidate| can_sweep(after_x, *candidate, profile.half_extent_cm))
        .unwrap_or(after_x);
    let facing = Facing::from_displacement(
        i64::from(position.x_cm) - i64::from(original.x_cm),
        i64::from(position.z_cm) - i64::from(original.z_cm),
    )
    .unwrap_or(pose.facing);
    MovePose { position, facing }
}
