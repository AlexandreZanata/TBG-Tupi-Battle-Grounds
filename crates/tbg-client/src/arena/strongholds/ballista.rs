//! Ballista stronghold: slim timber-and-iron platform, oversized crossbow
//! on rotating mount, winch and bolt rack.

use super::super::painted;
use super::common::{team_banner_piece, StrongholdSockets};
use crate::art::{mesh::Shape::*, palette::*};
use bevy::prelude::*;

pub fn pieces(own: bool) -> ([(Mesh, f32); 3], StrongholdSockets) {
    let at = |y: f32| Transform::from_xyz(0.0, y, 0.0);

    // Base: timber trestle & stone plinth with bolt bins
    let mut base_parts = vec![
        (Cyl(0.95, 0.30), STONE, at(0.15)),
        (Ring(0.025, 0.96, 360.0), IRON, at(0.30)),
        (
            Box(0.28, 0.45, 0.06),
            WOOD,
            Transform::from_xyz(0.85, 0.25, 0.0).with_rotation(Quat::from_rotation_y(1.57)),
        ),
    ];
    // Timber trestle struts
    for a in 0..6 {
        let angle = a as f32 / 6.0 * std::f32::consts::TAU;
        base_parts.push((
            Cyl(0.05, 0.70),
            WOOD,
            Transform::from_xyz(angle.cos() * 0.78, 0.60, angle.sin() * 0.78),
        ));
    }
    let base = painted(base_parts);

    // Mid: timber braced tower, iron winch columns, team banner
    let mut mid_parts = vec![
        (Cyl(0.75, 0.85), WOOD, at(1.35)),
        (Cyl(0.82, 0.08), IRON, at(1.80)),
        team_banner_piece(
            own,
            Vec2::new(0.38, 0.65),
            Transform::from_xyz(0.0, 1.35, 0.78),
        ),
    ];
    // Iron bolt rack along side
    for i in 0..4 {
        mid_parts.push((
            Box(0.04, 0.04, 0.40),
            IRON,
            Transform::from_xyz(0.68, 1.15 + i as f32 * 0.12, 0.0),
        ));
    }
    let mid = painted(mid_parts);

    // Crown: oversized rotating ballista turntable mount
    let crown_parts = vec![
        (Cyl(0.70, 0.12), IRON, at(1.90)),
        (Cyl(0.08, 0.25), BRASS, at(2.05)),
        // Turntable stock cradle
        (
            Box(0.16, 0.14, 0.75),
            WOOD,
            Transform::from_xyz(0.0, 2.15, 0.10),
        ),
        // Winch gear wheel
        (
            Cyl(0.10, 0.06),
            BRASS,
            Transform::from_xyz(0.12, 2.15, -0.15).with_rotation(Quat::from_rotation_z(1.57)),
        ),
    ];
    let crown = painted(crown_parts);

    let sockets = StrongholdSockets {
        turret_pivot: Vec3::new(0.0, 2.05, 0.0),
        muzzle: Vec3::new(0.0, 2.25, 0.65),
        hit_point: Vec3::new(0.82, 1.15, 0.0),
    };

    ([(base, 0.0), (mid, 0.33), (crown, 0.66)], sockets)
}
