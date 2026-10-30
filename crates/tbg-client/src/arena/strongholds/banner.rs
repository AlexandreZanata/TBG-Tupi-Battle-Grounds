//! Banner stronghold: tall narrow tower, raised platform, large pennons
//! and fluttering standard.

use super::super::painted;
use super::common::{team_banner_piece, StrongholdSockets};
use crate::art::{mesh::Shape::*, palette::*};
use bevy::prelude::*;

pub fn pieces(own: bool) -> ([(Mesh, f32); 3], StrongholdSockets) {
    let at = |y: f32| Transform::from_xyz(0.0, y, 0.0);
    let banner_color = if own { ALLY } else { ENEMY };

    // Base: stepped narrow stone plinth
    let base_parts = vec![
        (Cyl(0.92, 0.35), ROCK, at(0.175)),
        (Cyl(0.78, 0.55), STONE, at(0.60)),
        (
            Box(0.28, 0.45, 0.06),
            WOOD,
            Transform::from_xyz(0.76, 0.30, 0.0).with_rotation(Quat::from_rotation_y(1.57)),
        ),
    ];
    let base = painted(base_parts);

    // Mid: tall slender spire shaft with twin outward pennons
    let mut mid_parts = vec![
        (Cyl(0.68, 1.00), STONE, at(1.35)),
        (Cyl(0.74, 0.04), ROCK, at(1.85)),
        team_banner_piece(
            own,
            Vec2::new(0.36, 0.70),
            Transform::from_xyz(0.0, 1.35, 0.70),
        ),
    ];
    // Twin outward pennon staffs
    for (s, a) in [(-1.0f32, -0.65f32), (1.0, 0.65)] {
        mid_parts.push((
            Cyl(0.025, 0.75),
            WOOD,
            Transform::from_xyz(a, 1.55, 0.0).with_rotation(Quat::from_rotation_z(s * 0.45)),
        ));
        mid_parts.push((
            Box(0.32, 0.20, 0.02),
            banner_color,
            Transform::from_xyz(a + s * 0.22, 1.70, 0.0),
        ));
    }
    let mid = painted(mid_parts);

    // Crown: high observation platform with grand fluttering standard
    // Stays strictly under height budget <= 2.9 (gold finial at 2.81)
    let crown_parts = vec![
        (Cyl(0.76, 0.14), STONE, at(1.92)),
        // Center grand flagpole standard
        (Cyl(0.03, 0.80), WOOD, Transform::from_xyz(0.0, 2.35, -0.15)),
        (Ball(0.06), GOLD, Transform::from_xyz(0.0, 2.75, -0.15)),
        (
            Box(0.48, 0.30, 0.02),
            banner_color,
            Transform::from_xyz(0.24, 2.50, -0.15),
        ),
    ];
    let crown = painted(crown_parts);

    let sockets = StrongholdSockets {
        turret_pivot: Vec3::new(0.0, 2.05, 0.0),
        muzzle: Vec3::new(0.0, 2.25, 0.45),
        hit_point: Vec3::new(0.75, 1.30, 0.0),
    };

    ([(base, 0.0), (mid, 0.33), (crown, 0.66)], sockets)
}
