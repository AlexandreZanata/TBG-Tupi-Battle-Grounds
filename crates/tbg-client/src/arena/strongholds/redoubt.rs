//! Redoubt stronghold: low, wide, thick sloped walls, corner buttresses,
//! mantlet shield on turret.

use super::super::painted;
use super::common::{team_banner_piece, StrongholdSockets};
use crate::art::{mesh::Shape::*, palette::*};
use bevy::prelude::*;

pub fn pieces(own: bool) -> ([(Mesh, f32); 3], StrongholdSockets) {
    let at = |y: f32| Transform::from_xyz(0.0, y, 0.0);

    // Base: very wide low base with 4 heavy corner buttresses
    let mut base_parts = vec![
        (Frustum(1.14, 0.96, 0.50), ROCK, at(0.25)),
        (
            Box(0.35, 0.40, 0.08),
            WOOD,
            Transform::from_xyz(0.95, 0.30, 0.0).with_rotation(Quat::from_rotation_y(1.57)),
        ),
    ];
    // 4 angular corner buttresses
    for a in 0..4 {
        let angle = a as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
        base_parts.push((
            Frustum(0.35, 0.20, 0.65),
            STONE,
            Transform::from_xyz(angle.cos() * 0.92, 0.325, angle.sin() * 0.92)
                .with_rotation(Quat::from_rotation_y(-angle)),
        ));
    }
    let base = painted(base_parts);

    // Mid: thick low rampart walls, embrasures, team banner
    let mut mid_parts = vec![
        (Frustum(0.96, 0.85, 0.70), STONE, at(0.85)),
        (Cyl(0.86, 0.04), ROCK, at(1.20)),
        team_banner_piece(
            own,
            Vec2::new(0.48, 0.50),
            Transform::from_xyz(0.0, 0.85, 0.88),
        ),
    ];
    for x in [-0.35f32, 0.35] {
        mid_parts.push((
            Box(0.12, 0.35, 0.08),
            IRON,
            Transform::from_xyz(x, 1.05, 0.86),
        ));
    }
    let mid = painted(mid_parts);

    // Crown: mantlet shield on turret platform
    let mut crown_parts = vec![
        (Cyl(0.78, 0.12), STONE, at(1.26)),
        // Forward curved mantlet shield plate
        (
            Box(0.65, 0.36, 0.08),
            IRON,
            Transform::from_xyz(0.0, 1.50, 0.48),
        ),
        (
            Box(0.55, 0.30, 0.12),
            WOOD,
            Transform::from_xyz(0.0, 1.50, 0.46),
        ),
    ];
    // Side mantlet cheek plates
    for (s, x) in [(-1.0f32, -0.36f32), (1.0, 0.36)] {
        crown_parts.push((
            Box(0.10, 0.32, 0.28),
            IRON,
            Transform::from_xyz(x, 1.48, 0.36).with_rotation(Quat::from_rotation_y(s * 0.35)),
        ));
    }
    let crown = painted(crown_parts);

    let sockets = StrongholdSockets {
        turret_pivot: Vec3::new(0.0, 1.45, 0.0),
        muzzle: Vec3::new(0.0, 1.65, 0.55),
        hit_point: Vec3::new(0.98, 0.90, 0.0),
    };

    ([(base, 0.0), (mid, 0.33), (crown, 0.66)], sockets)
}
