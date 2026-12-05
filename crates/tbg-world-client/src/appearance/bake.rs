//! Bakes a look's shape into mesh copies once, on the CPU (ADR-0044 §2): no per-frame morph cost.

use bevy::{
    mesh::{VertexAttributeValues, skinning::SkinnedMeshBounds},
    prelude::*,
};

use super::shape::Weight;
use super::sidecar::Sidecar;

/// Dense displacement of every canonical vertex of one LOD.
pub struct Displacement {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
}

impl Displacement {
    pub fn new(sidecar: &Sidecar, weights: &[Weight], lod: usize) -> Self {
        let count = sidecar.vertices.get(lod).copied().unwrap_or(0) as usize;
        let mut positions = vec![Vec3::ZERO; count];
        let mut normals = vec![Vec3::ZERO; count];
        for weight in weights {
            let Some(deltas) = sidecar
                .targets
                .get(weight.target)
                .and_then(|target| target.lods.get(lod))
            else {
                continue;
            };
            for delta in deltas {
                let index = delta.index as usize;
                if let (Some(p), Some(n)) = (positions.get_mut(index), normals.get_mut(index)) {
                    *p += delta.position * weight.weight;
                    *n += delta.normal * weight.weight;
                }
            }
        }
        Self { positions, normals }
    }
}

fn float3(
    mesh: &Mesh,
    attribute: impl Into<bevy::mesh::MeshVertexAttributeId>,
) -> Option<Vec<[f32; 3]>> {
    match mesh.attribute(attribute)? {
        VertexAttributeValues::Float32x3(values) => Some(values.clone()),
        _ => None,
    }
}

/// The canonical body with the displacement applied. `None` when the layouts disagree, so a stale
/// sidecar shows the canonical body instead of a torn one.
pub fn bake_body(base: &Mesh, displacement: &Displacement) -> Option<Mesh> {
    let positions = float3(base, Mesh::ATTRIBUTE_POSITION)?;
    if positions.len() != displacement.positions.len() {
        return None;
    }
    let moved = positions
        .iter()
        .zip(&displacement.positions)
        .map(|(p, d)| (Vec3::from_array(*p) + *d).to_array())
        .collect();
    let normals = float3(base, Mesh::ATTRIBUTE_NORMAL).map(|normals| {
        normals
            .iter()
            .zip(&displacement.normals)
            .map(|(n, d)| {
                (Vec3::from_array(*n) + *d)
                    .normalize_or(Vec3::from_array(*n))
                    .to_array()
            })
            .collect::<Vec<_>>()
    });
    Some(finish(base, moved, normals))
}

/// A hair or beard module riding the displaced canonical vertices it is anchored to.
pub fn bake_module(base: &Mesh, displacement: &Displacement, anchors: &[u32]) -> Option<Mesh> {
    let positions = float3(base, Mesh::ATTRIBUTE_POSITION)?;
    if positions.len() != anchors.len() {
        return None;
    }
    let moved = positions
        .iter()
        .zip(anchors)
        .map(|(p, anchor)| {
            let delta = displacement
                .positions
                .get(*anchor as usize)
                .copied()
                .unwrap_or(Vec3::ZERO);
            (Vec3::from_array(*p) + delta).to_array()
        })
        .collect();
    Some(finish(base, moved, None))
}

fn finish(base: &Mesh, positions: Vec<[f32; 3]>, normals: Option<Vec<[f32; 3]>>) -> Mesh {
    let mut mesh = base.clone();
    if let (Some(normals), Some(VertexAttributeValues::Float32x4(tangents))) =
        (&normals, base.attribute(Mesh::ATTRIBUTE_TANGENT))
    {
        // Re-orthogonalise the authored tangents against the new normals (Gram–Schmidt).
        let tangents: Vec<[f32; 4]> = tangents
            .iter()
            .zip(normals)
            .map(|(t, n)| {
                let n = Vec3::from_array(*n);
                let t3 = Vec3::new(t[0], t[1], t[2]);
                let t3 = (t3 - n * n.dot(t3)).normalize_or(t3);
                [t3.x, t3.y, t3.z, t[3]]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    if let Some(normals) = normals {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    }
    let bounds = SkinnedMeshBounds::from_mesh(&mesh).ok();
    mesh.set_skinned_mesh_bounds(bounds);
    mesh
}

/// Half-width (x) and half-depth (z) of the body in a horizontal slab, for capsule scaling.
pub fn slab_extent(mesh: &Mesh, height: f32, half_thickness: f32) -> Option<Vec2> {
    let positions = float3(mesh, Mesh::ATTRIBUTE_POSITION)?;
    let mut extent = Vec2::ZERO;
    for p in positions {
        if (p[1] - height).abs() <= half_thickness {
            extent = extent.max(Vec2::new(p[0].abs(), p[2].abs()));
        }
    }
    (extent.x > 0.0).then_some(extent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::sidecar::{SparseDelta, tests::build};
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};

    fn triangle() -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3])
    }

    #[test]
    fn adr0044_bake_applies_weighted_sparse_deltas_and_anchors() {
        let delta = |index, x| SparseDelta {
            index,
            position: Vec3::new(x, 0.0, 0.0),
            normal: Vec3::ZERO,
        };
        let sidecar = Sidecar::parse(&build(
            1,
            3,
            &[
                ("body.fat+", vec![delta(1, 0.1)]),
                ("face.width+", vec![delta(1, 0.02), delta(2, 0.04)]),
            ],
        ))
        .unwrap();
        let weights = [
            Weight {
                target: 0,
                weight: 0.5,
            },
            Weight {
                target: 1,
                weight: 1.0,
            },
        ];
        let displacement = Displacement::new(&sidecar, &weights, 0);
        let body = bake_body(&triangle(), &displacement).unwrap();
        let positions = float3(&body, Mesh::ATTRIBUTE_POSITION).unwrap();
        assert!((positions[1][0] - 1.07).abs() < 1e-3);
        assert!((positions[2][0] - 0.04).abs() < 1e-3);
        let module = bake_module(&triangle(), &displacement, &[2, 2, 0]).unwrap();
        let moved = float3(&module, Mesh::ATTRIBUTE_POSITION).unwrap();
        assert!((moved[0][0] - 0.04).abs() < 1e-3);
        assert!(moved[2][0].abs() < 1e-6);
        // A layout mismatch never produces a torn mesh.
        assert!(bake_module(&triangle(), &displacement, &[0]).is_none());
    }
}
