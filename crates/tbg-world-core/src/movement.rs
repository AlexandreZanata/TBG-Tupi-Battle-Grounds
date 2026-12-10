//! Fixed-step integer movement shared by simulation and local prediction.

use crate::content::RegionDefinition;

pub const TICKS_PER_SECOND: u32 = 20;
pub const TICK_DURATION_MS: u32 = 50;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Position {
    pub x_cm: i32,
    pub z_cm: i32,
}

impl Position {
    pub const fn new(x_cm: i32, z_cm: i32) -> Self {
        Self { x_cm, z_cm }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Direction {
    x: i8,
    z: i8,
}

/// The largest analog steering component (ADR-0024).
pub const STEER_LIMIT: i8 = 127;

impl Direction {
    pub const NEUTRAL: Self = Self { x: 0, z: 0 };

    /// One of the eight keypad directions or neutral (C004).
    pub fn new(x: i8, z: i8) -> Option<Self> {
        ((-1..=1).contains(&x) && (-1..=1).contains(&z)).then_some(Self { x, z })
    }

    /// Any heading, as a vector of components in -127..=127 (ADR-0024).
    /// The step length does not depend on the vector's length.
    pub fn steer(x: i8, z: i8) -> Option<Self> {
        let range = -STEER_LIMIT..=STEER_LIMIT;
        (range.contains(&x) && range.contains(&z)).then_some(Self { x, z })
    }

    /// The steering vector that points from one position toward another.
    pub fn toward(from: Position, to: Position) -> Self {
        let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
        let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
        let largest = dx.abs().max(dz.abs());
        if largest == 0 {
            return Self::NEUTRAL;
        }
        let scale = |value: i64| (value * i64::from(STEER_LIMIT) / largest) as i8;
        Self {
            x: scale(dx),
            z: scale(dz),
        }
    }

    pub const fn components(self) -> (i8, i8) {
        (self.x, self.z)
    }

    pub const fn is_neutral(self) -> bool {
        self.x == 0 && self.z == 0
    }
}

/// Facing uses clockwise eighth turns beginning at positive Z (C007).
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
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

/// A facing's forward and left axes, scaled to 1000 (diagonals 707 each).
pub(crate) fn facing_axes(facing: Facing) -> ((i64, i64), (i64, i64)) {
    let (x, z): (i64, i64) = match facing {
        Facing::North => (0, 1),
        Facing::NorthEast => (1, 1),
        Facing::East => (1, 0),
        Facing::SouthEast => (1, -1),
        Facing::South => (0, -1),
        Facing::SouthWest => (-1, -1),
        Facing::West => (-1, 0),
        Facing::NorthWest => (-1, 1),
    };
    let scale = if x != 0 && z != 0 { 707 } else { 1_000 };
    let forward = (x * scale, z * scale);
    // With +Y up in a right-handed frame, a body facing +Z has its left hand
    // at +X (the asset convention of ART-007): left is (z, -x).
    (forward, (forward.1, -forward.0))
}

/// Nearest circle of a rounded, facing-aligned trunk, shared by input and simulation.
pub(crate) fn nearest_spine(
    center: Position,
    facing: Facing,
    length: i64,
    width: i64,
    at: Position,
) -> (Position, i32) {
    let ((x, z), _) = facing_axes(facing);
    let dx = i64::from(at.x_cm) - i64::from(center.x_cm);
    let dz = i64::from(at.z_cm) - i64::from(center.z_cm);
    let half = length - width;
    let along = ((dx * x + dz * z) / 1000).clamp(-half, half);
    (
        Position::new(
            center.x_cm + (along * x / 1000) as i32,
            center.z_cm + (along * z / 1000) as i32,
        ),
        width as i32,
    )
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

/// The longest step a body may take in one tick.
pub const MAX_STEP_CM: i32 = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MoveProfile {
    step_cm: u32,
    half_extent_cm: i32,
}

impl MoveProfile {
    pub fn new(step_cm: i32, half_extent_cm: i32) -> Option<Self> {
        let step_cm = u32::try_from(step_cm).ok()?;
        ((2..=MAX_STEP_CM as u32).contains(&step_cm) && (1..=200).contains(&half_extent_cm))
            .then_some(Self {
                step_cm,
                half_extent_cm,
            })
    }

    pub const fn half_extent_cm(self) -> i32 {
        self.half_extent_cm
    }

    /// The length of one full step.
    pub const fn step_cm(self) -> i32 {
        self.step_cm as i32
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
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
    let (x_step, z_step) = movement_offsets(profile, direction);
    let x_step = region.clamp_road_step(pose.position, x_step, profile.half_extent_cm());
    integrate_offsets(pose, profile, x_step, z_step, |from, to, half_extent| {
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
    clipped_step(region, pose, profile, direction, dx, dz)
}

/// Move straight toward a target at any heading without overshooting it.
pub(crate) fn glide_to(
    region: &RegionDefinition,
    pose: MovePose,
    profile: MoveProfile,
    target: Position,
) -> MovePose {
    let dx = i64::from(target.x_cm) - i64::from(pose.position.x_cm);
    let dz = i64::from(target.z_cm) - i64::from(pose.position.z_cm);
    let direction = Direction::toward(pose.position, target);
    clipped_step(region, pose, profile, direction, dx, dz)
}

fn clipped_step(
    region: &RegionDefinition,
    pose: MovePose,
    profile: MoveProfile,
    direction: Direction,
    dx: i64,
    dz: i64,
) -> MovePose {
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

pub(crate) fn movement_offsets(profile: MoveProfile, direction: Direction) -> (i32, i32) {
    if direction.x.abs() <= 1 && direction.z.abs() <= 1 {
        // The keypad rule of C004, unchanged.
        let magnitude = if direction.x != 0 && direction.z != 0 {
            (profile.step_cm * profile.step_cm / 2).isqrt()
        } else {
            profile.step_cm
        } as i32;
        return (
            magnitude * i32::from(direction.x),
            magnitude * i32::from(direction.z),
        );
    }
    // ADR-0024: one full step along the vector, truncated toward zero.
    let (x, z) = (i64::from(direction.x), i64::from(direction.z));
    let length = (x * x + z * z).isqrt().max(1);
    let step = i64::from(profile.step_cm);
    ((step * x / length) as i32, (step * z / length) as i32)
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
