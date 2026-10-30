//! Authoritative and visual stronghold look layer (D4).
//! Four kinds (Classic, Treasury, Redoubt, Ballista, Banner) with 3 HP states,
//! tier/branch add-ons, and tracking turret mounts.

pub mod ballista;
pub mod banner;
pub mod classic;
pub mod common;
pub mod damage;
pub mod redoubt;
pub mod tier;
pub mod treasury;
pub mod turret;

use bevy::prelude::*;
use crate::art::mesh;
use tbg_core::Seat;

pub use common::{look_for, sockets_for, StrongholdBranch, StrongholdKind, StrongholdLook, StrongholdSockets, STRONGHOLD_KINDS};
pub use damage::{update_damage, StrongholdPiece, StrongholdShake};
pub use tier::{addon_mesh, update_transitions, GrowthTransition, TierAddon};
pub use turret::{update_turrets, MuzzleSocket, TurretPivot};

#[derive(Component)]
pub struct StrongholdRoot {
    pub seat: Seat,
}

/// Spawns the stronghold structure for a seat.
/// Returns the root entity and total triangle count.
pub fn spawn_stronghold(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: Handle<StandardMaterial>,
    seat: Seat,
    own: bool,
    look: StrongholdLook,
    origin: Vec3,
) -> (Entity, usize) {
    let (pieces, sockets) = match look.kind {
        StrongholdKind::Classic => classic::pieces(own),
        StrongholdKind::Treasury => treasury::pieces(own),
        StrongholdKind::Redoubt => redoubt::pieces(own),
        StrongholdKind::Ballista => ballista::pieces(own),
        StrongholdKind::Banner => banner::pieces(own),
    };

    let root = commands
        .spawn((
            Transform::from_translation(origin),
            Visibility::Inherited,
            StrongholdRoot { seat },
            look,
        ))
        .id();

    let mut total_tris = 0;

    // Spawn the 3 damage pieces
    for (mesh, hide_below) in pieces {
        total_tris += mesh::triangles(&mesh);
        let piece_e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                StrongholdPiece {
                    own,
                    hide_below,
                    original_y: 0.0,
                },
            ))
            .id();
        commands.entity(root).add_child(piece_e);
    }

    // Spawn Tier/Branch add-on if applicable
    if let Some(add_mesh) = addon_mesh(look.kind, look.tier, look.branch) {
        total_tris += mesh::triangles(&add_mesh);
        let addon_e = commands
            .spawn((
                Mesh3d(meshes.add(add_mesh)),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                TierAddon {
                    min_tier: look.tier,
                    branch: look.branch,
                },
            ))
            .id();
        commands.entity(root).add_child(addon_e);
    }

    // Spawn turret pivot entity and muzzle
    let turret = TurretPivot::new(seat);
    let base_yaw = turret.current_yaw;
    let turret_e = commands
        .spawn((
            Transform::from_translation(sockets.turret_pivot)
                .with_rotation(Quat::from_rotation_y(base_yaw)),
            turret,
        ))
        .id();

    let muzzle_e = commands
        .spawn((
            Transform::from_translation(sockets.muzzle - sockets.turret_pivot),
            MuzzleSocket,
        ))
        .id();
    commands.entity(turret_e).add_child(muzzle_e);
    commands.entity(root).add_child(turret_e);

    (root, total_tris)
}
