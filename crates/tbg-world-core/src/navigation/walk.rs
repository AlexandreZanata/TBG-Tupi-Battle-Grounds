//! Leg following and leg checks (ADR-0026).
//!
//! A full step is split into whole centimeters per axis, so a heading can
//! be off by a few degrees; aiming at the far end of a long leg would drift
//! meters off the planned line. Legs are therefore followed by pursuit: the
//! pilot aims at a point a little ahead of its projection on the leg, which
//! pulls it back onto the line every step. `walk` runs exactly that with the
//! server's own integrator, so a leg it accepts is walked step for step the
//! same way by the authority. `line_clear` is the cheaper, conservative test
//! used while planning.

use super::body::Body;
use crate::{
    Direction, MovePose, MoveProfile, Position, content::RegionDefinition, movement::Facing,
    step_movement_with,
};

const LINE_SAMPLE_CM: i64 = 10;
/// The pursuit point is this far ahead of the projection on the leg.
const LOOKAHEAD_CM: i64 = 45;

/// The steering vector that follows the leg `start`→`end` from `at`.
pub(super) fn follow(start: Position, end: Position, at: Position) -> Direction {
    let (ax, az) = (i64::from(start.x_cm), i64::from(start.z_cm));
    let (lx, lz) = (i64::from(end.x_cm) - ax, i64::from(end.z_cm) - az);
    let length_sq = lx * lx + lz * lz;
    let length = length_sq.isqrt();
    if length == 0 {
        return Direction::toward(at, end);
    }
    let (px, pz) = (i64::from(at.x_cm) - ax, i64::from(at.z_cm) - az);
    let along = ((px * lx + pz * lz) / length).clamp(0, length);
    let ahead = (along + LOOKAHEAD_CM).min(length);
    if ahead >= length {
        return Direction::toward(at, end);
    }
    let aim = Position::new(
        (ax + lx * ahead / length) as i32,
        (az + lz * ahead / length) as i32,
    );
    Direction::toward(at, aim)
}

/// Follow the leg `from`→`to` with full steps until within `arrive_cm`,
/// exactly as the pilot steers and the server integrates. `None` when a step
/// would be cut by the region, or the body would touch an animal.
pub(super) fn walk(
    region: &RegionDefinition,
    profile: MoveProfile,
    from: Position,
    to: Position,
    arrive_cm: i32,
    bodies: &[Body],
) -> Option<Position> {
    // Analog steps truncate toward zero, so a step can fall a little short
    // of `step_cm`; the budget only guards against a walk that never ends.
    let step = i64::from(profile.step_cm().max(2));
    let budget = distance(from, to) * 2 / step + 4;
    let mut pose = MovePose {
        position: from,
        facing: Facing::North,
    };
    for _ in 0..budget {
        if distance(pose.position, to) <= i64::from(arrive_cm) {
            return Some(pose.position);
        }
        let mut cut = false;
        pose = step_movement_with(
            pose,
            profile,
            follow(from, to, pose.position),
            |a, b, extent| {
                let open = region.sweep_axis(a, b, extent);
                cut |= !open;
                open
            },
        );
        if cut
            || bodies
                .iter()
                .any(|body| body.touches(pose.position, profile.half_extent_cm()))
        {
            return None;
        }
    }
    (distance(pose.position, to) <= i64::from(arrive_cm)).then_some(pose.position)
}

/// A footprint of `extent` fits at every sample of the segment and keeps
/// `clearance` from every body.
pub(super) fn line_clear(
    region: &RegionDefinition,
    extent: i32,
    from: Position,
    to: Position,
    bodies: &[Body],
    clearance: i32,
) -> bool {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    let samples = (dx.abs().max(dz.abs()) / LINE_SAMPLE_CM).max(1);
    (0..=samples).all(|step| {
        let point = Position::new(
            (i64::from(from.x_cm) + dx * step / samples) as i32,
            (i64::from(from.z_cm) + dz * step / samples) as i32,
        );
        region.is_walkable(point, extent)
            && !bodies.iter().any(|body| body.touches(point, clearance))
    })
}

pub(crate) fn distance(from: Position, to: Position) -> i64 {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    (dx * dx + dz * dz).isqrt()
}
