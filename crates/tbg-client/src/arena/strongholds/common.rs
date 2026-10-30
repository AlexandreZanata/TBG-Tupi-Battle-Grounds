//! Shared pieces, team banners, and socket points for Strongholds.

use super::super::painted;
use crate::art::{mesh::Shape::*, palette::*};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Reflect)]
pub enum StrongholdKind {
    #[default]
    Classic,
    Treasury,
    Redoubt,
    Ballista,
    Banner,
}

pub const STRONGHOLD_KINDS: [StrongholdKind; 5] = [
    StrongholdKind::Classic,
    StrongholdKind::Treasury,
    StrongholdKind::Redoubt,
    StrongholdKind::Ballista,
    StrongholdKind::Banner,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Reflect)]
pub enum StrongholdBranch {
    #[default]
    Walls,
    Arms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Component, Reflect)]
pub struct StrongholdLook {
    pub kind: StrongholdKind,
    pub tier: u8,
    pub branch: StrongholdBranch,
}

impl Default for StrongholdLook {
    fn default() -> Self {
        Self {
            kind: StrongholdKind::Classic,
            tier: 0,
            branch: StrongholdBranch::Walls,
        }
    }
}

/// Sockets on the stronghold structure.
#[derive(Clone, Copy, Debug)]
pub struct StrongholdSockets {
    pub turret_pivot: Vec3,
    pub muzzle: Vec3,
    #[allow(dead_code)]
    pub hit_point: Vec3,
}

/// Returns the authoritative look for a seat, falling back to Classic T0 until core kind data exists (O-A1-1).
pub fn look_for(_view: Option<&tbg_core::MatchView>, _seat: tbg_core::Seat) -> StrongholdLook {
    StrongholdLook::default()
}

/// Returns sockets contract for a given kind.
#[allow(dead_code)]
pub fn sockets_for(kind: StrongholdKind) -> StrongholdSockets {
    match kind {
        StrongholdKind::Classic => super::classic::pieces(true).1,
        StrongholdKind::Treasury => super::treasury::pieces(true).1,
        StrongholdKind::Redoubt => super::redoubt::pieces(true).1,
        StrongholdKind::Ballista => super::ballista::pieces(true).1,
        StrongholdKind::Banner => super::banner::pieces(true).1,
    }
}

/// Base stone plinth shared or adapted by strongholds.
#[allow(dead_code)]
pub fn stone_plinth_mesh(radius: f32, height: f32) -> Mesh {
    painted(vec![
        (
            Cyl(radius, height),
            STONE,
            Transform::from_xyz(0.0, height * 0.5, 0.0),
        ),
        (
            Ring(0.02, radius + 0.02, 360.0),
            ROCK,
            Transform::from_xyz(0.0, height, 0.0),
        ),
    ])
}

/// Team banner piece for own (ALLY) or enemy (ENEMY).
pub fn team_banner_piece(
    own: bool,
    size: Vec2,
    transform: Transform,
) -> (crate::art::mesh::Shape, Color, Transform) {
    let color = if own { ALLY } else { ENEMY };
    (Box(size.x, size.y, 0.035), color, transform)
}
