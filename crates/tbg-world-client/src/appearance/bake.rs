//! Bakes a look's shape into mesh copies once, on the CPU (ADR-0047 §2): no per-frame morph cost.
//! ADR-0048: a body under worn pieces also drops the triangles they cover, once per look and
//! coverage, so cloth never fights the skin in depth or shadow.

use bevy::{
    mesh::{Indices, VertexAttributeValues, skinning::SkinnedMeshBounds},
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

/// Each vertex's dominant skin joint (the mesh's own joint index), or `None` without skinning.
fn dominant_joints(mesh: &Mesh) -> Option<Vec<u16>> {
    let (
        Some(VertexAttributeValues::Uint16x4(joints)),
        Some(VertexAttributeValues::Float32x4(weights)),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
    )
    else {
        return None;
    };
    Some(
        joints
            .iter()
            .zip(weights)
            .map(|(joint, weight)| {
                let strongest = (0..4)
                    .max_by(|a, b| weight[*a].total_cmp(&weight[*b]))
                    .unwrap_or(0);
                joint[strongest]
            })
            .collect(),
    )
}

/// The mesh without the triangles whose three vertices all have their dominant joint in
/// `hidden` (indexed by the mesh's joint index; ART-017). `None` when nothing would change.
pub fn hide_triangles(mesh: &Mesh, hidden: &[bool]) -> Option<Mesh> {
    let dominant = dominant_joints(mesh)?;
    let covered = |vertex: usize| {
        dominant
            .get(vertex)
            .is_some_and(|joint| hidden.get(usize::from(*joint)).copied().unwrap_or(false))
    };
    let kept: Vec<u32> = mesh
        .indices()?
        .iter()
        .collect::<Vec<_>>()
        .chunks_exact(3)
        .filter(|triangle| !triangle.iter().all(|v| covered(*v)))
        .flatten()
        .map(|v| *v as u32)
        .collect();
    if kept.len() == mesh.indices()?.len() {
        return None;
    }
    let mut cut = mesh.clone();
    cut.insert_indices(Indices::U32(kept));
    Some(cut)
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
    fn adr0047_bake_applies_weighted_sparse_deltas_and_anchors() {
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

    /// ADR-0047 §2 measurement: one look's bake at the family's scale. Run on demand with
    /// `cargo test --release -p tbg-world-client --lib -- --ignored adr0047_bake_cost`.
    #[test]
    #[ignore = "measurement"]
    fn adr0047_bake_cost_at_family_scale() {
        const VERTICES: u32 = 24_000;
        const TARGETS: usize = 62;
        let positions: Vec<[f32; 3]> = (0..VERTICES)
            .map(|i| [(i % 97) as f32 * 0.01, (i / 97) as f32 * 0.007, 0.0])
            .collect();
        let normals = vec![[0.0, 0.0, 1.0]; VERTICES as usize];
        let tangents = vec![[1.0, 0.0, 0.0, 1.0]; VERTICES as usize];
        let base = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
        // Each target touches a fifth of the body, as regional body and face targets do.
        let targets: Vec<(String, Vec<SparseDelta>)> = (0..TARGETS)
            .map(|t| {
                let deltas = (0..VERTICES / 5)
                    .map(|k| SparseDelta {
                        index: (k * 5 + t as u32) % VERTICES,
                        position: Vec3::splat(0.001),
                        normal: Vec3::splat(0.01),
                    })
                    .collect();
                (format!("body.t{t}+"), deltas)
            })
            .collect();
        let named: Vec<(&str, Vec<SparseDelta>)> = targets
            .iter()
            .map(|(n, d)| (n.as_str(), d.clone()))
            .collect();
        let sidecar = Sidecar::parse(&build(1, VERTICES, &named)).unwrap();
        // A typical look moves about half the sliders off neutral.
        let weights: Vec<Weight> = (0..TARGETS / 2)
            .map(|t| Weight {
                target: t * 2,
                weight: 0.6,
            })
            .collect();
        let runs = 20;
        let start = std::time::Instant::now();
        for _ in 0..runs {
            let displacement = Displacement::new(&sidecar, &weights, 0);
            std::hint::black_box(bake_body(&base, &displacement).unwrap());
        }
        let per_look = start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
        println!(
            "bake: {per_look:.2} ms per look ({VERTICES} vertices, {} weighted targets)",
            weights.len()
        );
        assert!(
            per_look < 50.0,
            "one look's bake must fit a loading hitch budget"
        );
    }

    #[test]
    fn adr0048_covered_regions_drop_only_triangles_wholly_inside_them() {
        // Two triangles: one skinned to joint 1 (covered), one straddling joints 1 and 2.
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0]; 5])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(vec![
                [1, 2, 0, 0],
                [1, 0, 0, 0],
                [2, 1, 0, 0],
                [2, 0, 0, 0],
                [1, 0, 0, 0],
            ]),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_WEIGHT,
            vec![
                [0.7, 0.3, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.6, 0.4, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ],
        )
        .with_inserted_indices(Indices::U32(vec![0, 1, 4, 1, 2, 3]));
        let hidden = [false, true, false];
        let cut = hide_triangles(&mesh, &hidden).unwrap();
        let kept: Vec<usize> = cut.indices().unwrap().iter().collect();
        assert_eq!(
            kept,
            vec![1, 2, 3],
            "the straddling triangle keeps the seam closed"
        );
        assert!(
            hide_triangles(&mesh, &[false; 3]).is_none(),
            "nothing covered: no copy"
        );
        assert!(
            hide_triangles(&triangle(), &hidden).is_none(),
            "unskinned: untouched"
        );
    }
}
