//! The MID layer of a dressed region (ADR-0068): far clusters merged into a few sector meshes
//! that share one material, never cast or receive shadows and hang under the region root.

use bevy::prelude::*;

use super::seam::Cut;
use crate::game::{landscape::far, world_layout::Layout};

/// ADR-0068 MID layer: the far clusters as a few merged sector meshes with one material.
pub(super) fn spawn_far(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    key: &str,
    layout: &Layout,
    cut: Cut,
    root: Entity,
) {
    let mut placed = far::place(key, &layout.relief, &layout.landscape.far.clusters);
    placed.retain(|part| cut.contains(part.at.x));
    let material = materials.add(far::material());
    let sectors = far::meshes(&layout.relief, &placed);
    debug!(
        objects = placed.len(),
        sectors = sectors.len(),
        "far clusters"
    );
    for (index, mesh) in sectors.into_iter().enumerate() {
        commands.spawn((
            Name::new(format!("Far cluster {index}")),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            bevy::light::NotShadowCaster,
            bevy::light::NotShadowReceiver,
            ChildOf(root),
        ));
    }
}
