//! Classic stone tower (D4 fallback and today's live stronghold).

use super::super::painted;
use super::common::{team_banner_piece, StrongholdSockets};
use crate::art::{mesh::Shape::*, palette::*};
use bevy::prelude::*;

const BASE: &[[f32; 2]] = &[[1.0, 0.0], [1.0, 0.18], [0.82, 0.24], [0.76, 0.95]];
const MID: &[[f32; 2]] = &[[0.76, 0.95], [0.7, 1.65], [0.84, 1.75], [0.84, 1.85]];

pub fn pieces(own: bool) -> ([(Mesh, f32); 3], StrongholdSockets) {
    let at = |y: f32| Transform::from_xyz(0.0, y, 0.0);
    let mut base_parts = vec![
        (Lathe(BASE), STONE, at(0.0)),
        (Cyl(0.76, 0.02), STONE, at(0.95)),
        (
            Box(0.32, 0.5, 0.06),
            WOOD,
            Transform::from_xyz(0.78, 0.25, 0.0).with_rotation(Quat::from_rotation_y(1.57)),
        ),
    ];
    for y in [0.24, 0.59, 0.94] {
        base_parts.push((
            Ring(0.016, if y < 0.3 { 0.83 } else { 0.77 }, 360.0),
            ROCK,
            at(y),
        ));
    }
    let base = painted(base_parts);

    let mid = painted(vec![
        (Lathe(MID), STONE, at(0.0)),
        (Cyl(0.84, 0.02), ROCK, at(1.85)),
        team_banner_piece(
            own,
            Vec2::new(0.44, 0.65),
            Transform::from_xyz(0.0, 1.25, 0.77),
        ),
    ]);

    let mut crown = Vec::new();
    crown.push((
        Box(0.13, 0.13, 0.025),
        LINEN,
        Transform::from_xyz(0.0, 1.30, 0.80).with_rotation(Quat::from_rotation_z(0.785)),
    ));
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        crown.push((
            Box(0.16, 0.22, 0.11),
            ROCK,
            Transform::from_xyz(a.cos() * 0.76, 1.96, a.sin() * 0.76)
                .with_rotation(Quat::from_rotation_y(-a)),
        ));
    }
    let crown_mesh = painted(crown);

    let sockets = StrongholdSockets {
        turret_pivot: Vec3::new(0.0, 1.95, 0.0),
        muzzle: Vec3::new(0.0, 2.15, 0.45),
        hit_point: Vec3::new(0.80, 1.20, 0.0),
    };

    ([(base, 0.0), (mid, 0.33), (crown_mesh, 0.66)], sockets)
}
