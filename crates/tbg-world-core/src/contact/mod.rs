//! Dynamic Body Contact between living bodies: volumes, broad phase and solver (ADR-0044).

mod grid;
mod shape;
mod solver;
#[cfg(test)]
mod tests;

pub use grid::{ContactGrid, GridStats};
pub use shape::{
    BodyShape, Bounds, Capsule, MAX_CAPSULES, PlacedBody, Segment, Separation, separation,
};
pub use solver::{BodyPhysics, ContactBody, ContactSolver, ContactStats, Resolved, SolverTuning};
