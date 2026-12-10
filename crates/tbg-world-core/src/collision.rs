//! Deterministic integer Space Blocking & Sweep-and-Slide controller (MOTION08-09).
//!
//! Server-authoritative horizontal body separation using integer centimeters
//! and the existing `SpatialIndex` broad-phase. No floats, no meshes, no bone
//! transforms. Chokepoint anti-blocking safeguards ensure passage triggers,
//! arrival spawn pads, and Casa da Montaria never deadlock under crowd traffic.

use crate::{
    Direction, MovePose, MoveProfile, Position, content::RegionDefinition,
    movement::movement_offsets,
};

/// Minimum separation margin kept between blocking body footprints (cm).
pub const BODY_MARGIN_CM: i32 = 4;

/// Keep the authored climb distance when it clears both bodies, and step
/// farther out for a mount wider than the original saddle animation.
pub fn dismount_clearance_cm(authored_cm: i32, mount_extent_cm: i32, rider_extent_cm: i32) -> i32 {
    authored_cm.max(mount_extent_cm + rider_extent_cm + BODY_MARGIN_CM)
}

/// Authoritative Space Blocking categories (MOTION08).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CollisionCategory {
    StaticObstacle,
    MountedPlayer,
    OnFootPlayer,
    ParkedMount,
    FarmCreature,
    HostileCreature,
    DecorativeEntity,
}

impl CollisionCategory {
    /// Explicit collision matrix defining which entity categories block each other.
    pub const fn blocks(self, other: Self) -> bool {
        match (self, other) {
            (Self::DecorativeEntity, _) | (_, Self::DecorativeEntity) => false,
            (_, Self::StaticObstacle) | (Self::StaticObstacle, _) => true,
            (
                Self::MountedPlayer
                | Self::OnFootPlayer
                | Self::ParkedMount
                | Self::FarmCreature
                | Self::HostileCreature,
                Self::MountedPlayer
                | Self::OnFootPlayer
                | Self::ParkedMount
                | Self::FarmCreature
                | Self::HostileCreature,
            ) => true,
        }
    }
}

/// One live entity's horizontal collider in integer centimeters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyCollider {
    pub center: Position,
    pub radius_cm: i32,
    pub category: CollisionCategory,
}

impl BodyCollider {
    /// Squared Euclidean center distance in cm^2.
    pub fn dist_sq(self, at: Position) -> i64 {
        let dx = i64::from(at.x_cm) - i64::from(self.center.x_cm);
        let dz = i64::from(at.z_cm) - i64::from(self.center.z_cm);
        dx * dx + dz * dz
    }

    /// True when a body of `radius_cm` at `at` penetrates this collider.
    pub fn overlaps(self, at: Position, radius_cm: i32) -> bool {
        let min_dist = i64::from(
            self.radius_cm
                .saturating_add(radius_cm)
                .saturating_add(BODY_MARGIN_CM),
        );
        self.dist_sq(at) < min_dist * min_dist
    }
}

/// True if placing a body of `radius_cm` at `candidate` is clear of all blocking
/// neighbors. If the mover is already overlapping a neighbor (or in a chokepoint
/// escape zone), any move that strictly increases separation is admitted so
/// crowds and spawn pads can never permanently deadlock.
pub fn clear_of_bodies(
    from: Position,
    candidate: Position,
    radius_cm: i32,
    mover: CollisionCategory,
    neighbors: &[BodyCollider],
    allow_overlap_escape: bool,
) -> bool {
    for &other in neighbors {
        if !mover.blocks(other.category) {
            continue;
        }
        let min_dist = i64::from(
            other
                .radius_cm
                .saturating_add(radius_cm)
                .saturating_add(BODY_MARGIN_CM),
        );
        let min_sq = min_dist * min_dist;
        let next_sq = other.dist_sq(candidate);
        if next_sq < min_sq {
            let cur_sq = other.dist_sq(from);
            // Allow separation if already penetrating, or soft pass-through inside
            // chokepoints (spawn pads / passage corridors) to prevent grief-blocking.
            if allow_overlap_escape || (cur_sq < min_sq && next_sq > cur_sq) {
                continue;
            }
            return false;
        }
    }
    true
}

/// True if a static candidate landing point is clear of every blocking body
/// (used by MOTION10 dismount candidate ring validation).
pub fn point_clear_of_bodies(
    point: Position,
    radius_cm: i32,
    mover: CollisionCategory,
    neighbors: &[BodyCollider],
) -> bool {
    neighbors
        .iter()
        .all(|other| !mover.blocks(other.category) || !other.overlaps(point, radius_cm))
}

/// Deterministic integer `Sweep and Slide` kinematic step (MOTION09).
///
/// 1. Tries full intended displacement `(dx, dz)` through static geometry and
///    dynamic blocking bodies.
/// 2. On dynamic contact, projects displacement onto the contact tangent
///    aligned with intended travel for smooth sliding around dinosaurs/players.
/// 3. Falls back to single-axis slides `(dx, 0)` and `(0, dz)`.
/// Bounded to at most 4 candidate tests: deterministic, zero tunneling, zero jitter.
pub fn sweep_and_slide(
    region: &RegionDefinition,
    pose: MovePose,
    profile: MoveProfile,
    direction: Direction,
    mover: CollisionCategory,
    neighbors: &[BodyCollider],
    allow_overlap_escape: bool,
) -> MovePose {
    if direction.is_neutral() {
        return pose;
    }
    let (dx, dz) = movement_offsets(profile, direction);
    if dx == 0 && dz == 0 {
        return pose;
    }
    let extent = profile.half_extent_cm();
    let origin = pose.position;

    let try_step = |step_x: i32, step_z: i32| -> Option<Position> {
        let step_x = region.clamp_road_step(origin, step_x, extent);
        let mid_x = origin.x_cm.checked_add(step_x)?;
        let mid = Position::new(mid_x, origin.z_cm);
        if !region.sweep_axis(origin, mid, extent) {
            return None;
        }
        let end_z = origin.z_cm.checked_add(step_z)?;
        let end = Position::new(mid_x, end_z);
        if !region.sweep_axis(mid, end, extent) {
            return None;
        }
        clear_of_bodies(origin, end, extent, mover, neighbors, allow_overlap_escape).then_some(end)
    };

    // 1. Direct full step (fastest common path).
    if let Some(end) = try_step(dx, dz) {
        return finish_pose(pose, origin, end);
    }

    // 2. Tangential slide around the closest blocking dynamic collider!
    if let Some((tx, tz)) = tangent_slide(origin, dx, dz, extent, mover, neighbors) {
        if let Some(end) = try_step(tx, tz) {
            return finish_pose(pose, origin, end);
        }
    }

    // 3. Deterministic axis-aligned fallback slides (order by larger component).
    let axes = if dx.abs() >= dz.abs() {
        [(dx, 0), (0, dz)]
    } else {
        [(0, dz), (dx, 0)]
    };
    for (ax, az) in axes {
        if (ax != 0 || az != 0)
            && let Some(end) = try_step(ax, az)
        {
            return finish_pose(pose, origin, end);
        }
    }

    // Blocked on all slides: keep position, update facing toward intent.
    MovePose {
        position: origin,
        facing: crate::Facing::from_displacement(i64::from(dx), i64::from(dz))
            .unwrap_or(pose.facing),
    }
}

fn tangent_slide(
    origin: Position,
    dx: i32,
    dz: i32,
    extent: i32,
    mover: CollisionCategory,
    neighbors: &[BodyCollider],
) -> Option<(i32, i32)> {
    let target = Position::new(
        origin.x_cm.saturating_add(dx),
        origin.z_cm.saturating_add(dz),
    );
    let blocker = neighbors
        .iter()
        .filter(|other| mover.blocks(other.category) && other.overlaps(target, extent))
        .min_by_key(|other| other.dist_sq(origin))?;
    let nx = i64::from(origin.x_cm) - i64::from(blocker.center.x_cm);
    let nz = i64::from(origin.z_cm) - i64::from(blocker.center.z_cm);
    let n_len_sq = nx * nx + nz * nz;
    if n_len_sq == 0 {
        return None;
    }
    // Two perpendicular tangents: (-nz, nx) and (nz, -nx). Pick the one aligned with (dx, dz).
    let (vx, vz) = (i64::from(dx), i64::from(dz));
    let (mut tx, mut tz) = (-nz, nx);
    let dot = vx * tx + vz * tz;
    if dot < 0 {
        tx = -tx;
        tz = -tz;
    }
    let t_len = (tx * tx + tz * tz).isqrt().max(1);
    let speed = (vx * vx + vz * vz).isqrt();
    // Slide at ~82% of intended speed along tangent for natural friction against large dinosaurs.
    let slide_len = (speed * 82) / 100;
    let sx = (tx * slide_len / t_len) as i32;
    let sz = (tz * slide_len / t_len) as i32;
    (sx != 0 || sz != 0).then_some((sx, sz))
}

fn finish_pose(pose: MovePose, origin: Position, end: Position) -> MovePose {
    let facing = crate::Facing::from_displacement(
        i64::from(end.x_cm) - i64::from(origin.x_cm),
        i64::from(end.z_cm) - i64::from(origin.z_cm),
    )
    .unwrap_or(pose.facing);
    MovePose {
        position: end,
        facing,
    }
}
