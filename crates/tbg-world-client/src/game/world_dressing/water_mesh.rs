//! Riverbed and organic pond water mesh spawner for dressed online regions.

use bevy::{
    asset::RenderAssetUsages, light::NotShadowCaster, mesh::Indices, mesh::PrimitiveTopology,
    prelude::*,
};

use super::super::{
    water::{self, WaterMaterial},
    world_layout::{Layout, pond_rim_offset},
};

pub(super) fn spawn_water(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<WaterMaterial>,
    layout: &Layout,
    root: Entity,
) {
    for area in &layout.water {
        let center = area.center();
        let (_, mud, _) = layout.ground_biome(center);
        let water = materials.add(water::pond_material(mud > 0.0));
        commands.spawn((
            Name::new("Pond"),
            Mesh3d(meshes.add(organic_pond_mesh(*area))),
            MeshMaterial3d(water),
            NotShadowCaster,
            Transform::from_xyz(center.x, 0.032, center.y),
            ChildOf(root),
        ));
    }
}

/// Build an organic multi-ring pond disc filling `area` with vertex color red
/// storing shore-to-center depth (0 at bank -> 1 in center) for `water.wesl`.
fn organic_pond_mesh(area: Rect) -> Mesh {
    let rx = (area.width() * 0.5 - 0.16).max(0.4);
    let rz = (area.height() * 0.5 - 0.16).max(0.4);
    let center = area.center();
    let segments: u32 = 40;
    let rings: u32 = 4;
    let mut positions = Vec::with_capacity((1 + segments * rings) as usize);
    let mut normals = Vec::with_capacity(positions.capacity());
    let mut uvs = Vec::with_capacity(positions.capacity());
    let mut colors = Vec::with_capacity(positions.capacity());
    positions.push([0.0, 0.0, 0.0]);
    normals.push([0.0, 1.0, 0.0]);
    uvs.push([0.5, 0.5]);
    colors.push([1.0, 0.0, 0.0, 1.0]);
    for ring in 1..=rings {
        let frac = ring as f32 / rings as f32;
        let depth = (1.0 - frac).powf(0.82);
        for seg in 0..segments {
            let angle = std::f32::consts::TAU * seg as f32 / segments as f32;
            let rim = pond_rim_offset(center, rx, rz, angle);
            let p = rim * frac;
            positions.push([p.x, 0.0, p.y]);
            normals.push([0.0, 1.0, 0.0]);
            uvs.push([0.5 + 0.5 * p.x / rx, 0.5 + 0.5 * p.y / rz]);
            colors.push([depth, 0.0, 0.0, 1.0]);
        }
    }
    let mut indices = Vec::new();
    for seg in 0..segments {
        let next = (seg + 1) % segments;
        indices.extend_from_slice(&[0, 1 + next, 1 + seg]);
    }
    for ring in 1..rings {
        let inner = 1 + (ring - 1) * segments;
        let outer = 1 + ring * segments;
        for seg in 0..segments {
            let next = (seg + 1) % segments;
            indices.extend_from_slice(&[
                inner + seg,
                inner + next,
                outer + seg,
                inner + next,
                outer + next,
                outer + seg,
            ]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
