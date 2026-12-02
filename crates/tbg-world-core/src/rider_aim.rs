//! Fixed-point mounted firing sector in the server's eight-way body frame.

use crate::{MovePose, Position, movement::facing_axes};

/// Test the catalog sector against both positions in the current simulation tick.
/// A target exactly abeam is always inside. Rearward displacement is bounded
/// relative to lateral displacement, so diagonals need no normalization.
pub fn mounted_shot_in_arc(pose: MovePose, target: Position, rear_permille: u16) -> bool {
    let dx = i64::from(target.x_cm) - i64::from(pose.position.x_cm);
    let dz = i64::from(target.z_cm) - i64::from(pose.position.z_cm);
    let ((fx, fz), (lx, lz)) = facing_axes(pose.facing);
    let forward = fx * dx + fz * dz;
    let lateral = lx * dx + lz * dz;
    forward * 1_000 >= -lateral.abs() * i64::from(rear_permille)
}
