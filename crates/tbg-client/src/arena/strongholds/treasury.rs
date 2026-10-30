//! Treasury stronghold: squat vault keep, brass-banded gate, coin-chest roof,
//! gilded crown and ballast sacks.

use super::super::painted;
use super::common::{team_banner_piece, StrongholdSockets};
use crate::art::{mesh::Shape::*, palette::*};
use bevy::prelude::*;

pub fn pieces(own: bool) -> ([(Mesh, f32); 3], StrongholdSockets) {
    let at = |y: f32| Transform::from_xyz(0.0, y, 0.0);

    // Base: squat stone foundation, brass-banded gate, sacks of coin
    let mut base_parts = vec![
        (Cyl(1.08, 0.35), STONE, at(0.175)),
        (Box(0.95, 0.70, 0.95), ROCK, at(0.70)),
        // Brass-banded vault gate
        (
            Box(0.40, 0.55, 0.08),
            BRASS,
            Transform::from_xyz(0.96, 0.45, 0.0).with_rotation(Quat::from_rotation_y(1.57)),
        ),
        (
            Box(0.34, 0.48, 0.10),
            IRON,
            Transform::from_xyz(0.96, 0.45, 0.0).with_rotation(Quat::from_rotation_y(1.57)),
        ),
    ];
    // Ballast sacks around the foundation
    for a in [0.8f32, 2.3, 3.8, 5.2] {
        base_parts.push((
            Ball(0.16),
            LEATHER,
            Transform::from_xyz(a.cos() * 0.98, 0.16, a.sin() * 0.98),
        ));
    }
    let base = painted(base_parts);

    // Mid: vault walls, brass corner studs, and team banner
    let mut mid_parts = vec![
        (Box(0.88, 0.80, 0.88), STONE, at(1.45)),
        (Ring(0.03, 0.92, 360.0), BRASS, at(1.10)),
        (Ring(0.03, 0.90, 360.0), BRASS, at(1.80)),
        team_banner_piece(
            own,
            Vec2::new(0.40, 0.60),
            Transform::from_xyz(0.0, 1.45, 0.90),
        ),
    ];
    // Brass vault corner reinforcement blocks
    for x in [-0.44f32, 0.44] {
        for z in [-0.44f32, 0.44] {
            mid_parts.push((
                Box(0.12, 0.75, 0.12),
                BRASS,
                Transform::from_xyz(x, 1.45, z),
            ));
        }
    }
    let mid = painted(mid_parts);

    // Crown: coin-chest roof, gilded gold battlements
    let mut crown_parts = vec![
        (Box(0.78, 0.28, 0.78), WOOD, at(1.99)),
        (
            Cyl(0.12, 0.65),
            GOLD,
            Transform::from_xyz(0.0, 2.15, 0.0).with_rotation(Quat::from_rotation_z(1.57)),
        ),
    ];
    // Gilded crenellations
    for a in 0..4 {
        let angle = a as f32 * std::f32::consts::FRAC_PI_2;
        crown_parts.push((
            Box(0.18, 0.20, 0.18),
            GOLD,
            Transform::from_xyz(angle.cos() * 0.40, 2.12, angle.sin() * 0.40),
        ));
    }
    let crown = painted(crown_parts);

    let sockets = StrongholdSockets {
        turret_pivot: Vec3::new(0.0, 2.15, 0.0),
        muzzle: Vec3::new(0.0, 2.30, 0.45),
        hit_point: Vec3::new(0.95, 1.10, 0.0),
    };

    ([(base, 0.0), (mid, 0.33), (crown, 0.66)], sockets)
}
