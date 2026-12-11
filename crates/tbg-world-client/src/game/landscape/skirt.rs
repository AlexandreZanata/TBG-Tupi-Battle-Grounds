//! The MID-layer landscape skirt (ADR-0068): a coarse terrain mesh from the edge of the
//! one-metre ground out to the fog, built from the same height function.
//!
//! The skirt is a tensor-product grid. Its lines across the fine ground keep the fine one-metre
//! spacing, so every vertex on the seam is a vertex of the fine mesh and no crack can open;
//! outward the rows grow coarser with distance. Cells over the fine ground are left out. The
//! grid is cut into blocks so each one is culled on its own, and it never casts shadows.

use bevy::{asset::RenderAssetUsages, mesh::Indices, mesh::PrimitiveTopology, prelude::*};

/// Vertex attributes the ground material reads, for one skirt vertex.
pub(in crate::game) struct Surface {
    pub color: [f32; 4],
    pub fabric: [f32; 2],
    pub variation: [f32; 2],
}

/// Grid lines per block side.
const BLOCK_LINES: usize = 40;
const FIRST_ROW_M: f32 = 1.5;
const ROW_GROWTH: f32 = 1.2;
const MAX_ROW_M: f32 = 12.0;

/// Outward offsets of the coarse rows beyond the fine ground, ending at `reach`.
fn rows(reach: f32) -> Vec<f32> {
    let (mut offsets, mut step, mut at) = (Vec::new(), FIRST_ROW_M, 0.0);
    while at < reach {
        at = (at + step).min(reach);
        offsets.push(at);
        step = (step * ROW_GROWTH).min(MAX_ROW_M);
    }
    offsets
}

/// Grid lines along one axis: coarse below `lo`, every metre from `lo` to `hi`, coarse above.
fn lines(lo: f32, hi: f32, reach: f32) -> Vec<f32> {
    let outward = rows(reach);
    let mut result: Vec<f32> = outward.iter().rev().map(|offset| lo - offset).collect();
    let metres = (hi - lo).round() as i32;
    result.extend((0..=metres).map(|step| lo + step as f32));
    result.extend(outward.iter().map(|offset| hi + offset));
    result
}

/// Build the skirt around `inner` (the fine ground's exact extent, whole metres).
pub(in crate::game) fn meshes(
    inner: Rect,
    reach: f32,
    x_range: [f32; 2],
    height: impl Fn(Vec2) -> f32,
    surface: impl Fn(Vec2, Vec3) -> Surface,
) -> Vec<Mesh> {
    let xs: Vec<_> = lines(inner.min.x, inner.max.x, reach)
        .into_iter()
        .filter(|x| x_range[0] <= *x && *x <= x_range[1])
        .collect();
    let zs = lines(inner.min.y, inner.max.y, reach);
    let heights = sample_heights(&xs, &zs, inner, &height);
    Grid {
        xs: &xs,
        zs: &zs,
        heights: &heights,
    }
    .meshes(inner, &surface)
}

/// Mark every axis line touched by an emitted block, including its normal taps.
fn needed_lines(lines: &[f32], min: f32, max: f32) -> Vec<bool> {
    let mut needed = vec![false; lines.len()];
    let last = lines.len().saturating_sub(1);
    for cells in block_ranges(lines.len()) {
        let first_center = (lines[cells.start] + lines[cells.start + 1]) * 0.5;
        let last_center = (lines[cells.end - 1] + lines[cells.end]) * 0.5;
        if min <= first_center && last_center <= max {
            continue;
        }
        needed[cells.start.saturating_sub(1)..=(cells.end + 1).min(last)].fill(true);
    }
    needed
}

fn block_ranges(lines: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    let last = lines.saturating_sub(1);
    (0..last)
        .step_by(BLOCK_LINES)
        .map(move |start| start..(start + BLOCK_LINES).min(last))
}

fn sample_heights(xs: &[f32], zs: &[f32], inner: Rect, height: &impl Fn(Vec2) -> f32) -> Vec<f32> {
    let needed_x = needed_lines(xs, inner.min.x, inner.max.x);
    let needed_z = needed_lines(zs, inner.min.y, inner.max.y);
    let mut heights = Vec::with_capacity(xs.len() * zs.len());
    // A grid block emits whenever its cell centers extend past either inner axis.
    // Keep dense indexing for Grid, evaluating only emitted vertices and their normal taps.
    for (&z, sample_row) in zs.iter().zip(needed_z) {
        heights.extend(xs.iter().zip(&needed_x).map(|(&x, &sample_column)| {
            if sample_column || sample_row {
                height(Vec2::new(x, z))
            } else {
                0.0
            }
        }));
    }
    heights
}

struct Grid<'a> {
    xs: &'a [f32],
    zs: &'a [f32],
    heights: &'a [f32],
}

impl Grid<'_> {
    fn meshes(&self, inner: Rect, surface: &impl Fn(Vec2, Vec3) -> Surface) -> Vec<Mesh> {
        let mut result = Vec::new();
        for cells_z in block_ranges(self.zs.len()) {
            for cells_x in block_ranges(self.xs.len()) {
                if let Some(mesh) = self.block(inner, cells_x, cells_z.clone(), surface) {
                    result.push(mesh);
                }
            }
        }
        result
    }

    fn point(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(self.xs[i], self.heights[j * self.xs.len() + i], self.zs[j])
    }

    fn normal(&self, i: usize, j: usize) -> Vec3 {
        let (w, h) = (self.xs.len() - 1, self.zs.len() - 1);
        let along_x = self.point((i + 1).min(w), j) - self.point(i.saturating_sub(1), j);
        let along_z = self.point(i, (j + 1).min(h)) - self.point(i, j.saturating_sub(1));
        along_z.cross(along_x).normalize_or(Vec3::Y)
    }

    fn block(
        &self,
        inner: Rect,
        cells_x: std::ops::Range<usize>,
        cells_z: std::ops::Range<usize>,
        surface: &impl Fn(Vec2, Vec3) -> Surface,
    ) -> Option<Mesh> {
        let covered = |i: usize, j: usize| {
            let center = Vec2::new(
                (self.xs[i] + self.xs[i + 1]) * 0.5,
                (self.zs[j] + self.zs[j + 1]) * 0.5,
            );
            inner.contains(center)
        };
        if cells_z
            .clone()
            .all(|j| cells_x.clone().all(|i| covered(i, j)))
        {
            return None;
        }
        let side = cells_x.len() + 1;
        let (mut positions, mut normals, mut colors, mut fabric, mut variation) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for j in cells_z.start..=cells_z.end {
            for i in cells_x.start..=cells_x.end {
                let (p, n) = (self.point(i, j), self.normal(i, j));
                let attributes = surface(p.xz(), n);
                positions.push(p.to_array());
                normals.push(n.to_array());
                colors.push(attributes.color);
                fabric.push(attributes.fabric);
                variation.push(attributes.variation);
            }
        }
        let mut indices = Vec::new();
        for (row, j) in cells_z.clone().enumerate() {
            for (column, i) in cells_x.clone().enumerate() {
                if covered(i, j) {
                    continue;
                }
                let a = (row * side + column) as u32;
                let (b, c, d) = (a + 1, a + side as u32, a + side as u32 + 1);
                // The same diagonal as the fine ground, so the seam row matches it exactly.
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        Some(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, fabric)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, variation)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(indices)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seam_rows_are_fine_ground_vertices_and_rows_grow_outward() {
        let xs = lines(-48.0, 72.0, 120.0);
        for metre in -48..=72 {
            assert!(xs.contains(&(metre as f32)), "{metre}");
        }
        assert_eq!(xs.first().copied(), Some(-168.0));
        assert_eq!(xs.last().copied(), Some(192.0));
        let offsets = rows(120.0);
        assert!(offsets.windows(2).all(|w| w[1] > w[0]));
        assert!(offsets.len() < 24, "{} rows", offsets.len());
    }

    #[test]
    fn the_skirt_leaves_the_fine_ground_uncovered() {
        let inner = Rect::from_corners(Vec2::new(-24.0, -24.0), Vec2::new(24.0, 24.0));
        let blank = |_: Vec2, _: Vec3| Surface {
            color: [1.0; 4],
            fabric: [0.0; 2],
            variation: [0.5; 2],
        };
        let meshes = meshes(
            inner,
            60.0,
            [f32::NEG_INFINITY, f32::INFINITY],
            |_| 0.0,
            blank,
        );
        assert!(!meshes.is_empty());
        for mesh in &meshes {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            let Some(Indices::U32(indices)) = mesh.indices() else {
                panic!("indices")
            };
            for triangle in indices.chunks(3) {
                let center = triangle
                    .iter()
                    .map(|i| Vec2::new(positions[*i as usize][0], positions[*i as usize][2]))
                    .sum::<Vec2>()
                    / 3.0;
                assert!(!inner.contains(center), "{center}");
            }
        }
    }

    /// C022-I01 and C022-I02: the shared floor ships the exact same geometry on every backend.
    #[test]
    fn sampled_skirt_preserves_mesh_bytes_and_normals_at_edges_and_road_cuts() {
        use std::cell::Cell;
        let surface = |at: Vec2, face: Vec3| Surface {
            color: [face.x, face.y, face.z, 1.0],
            fabric: at.to_array(),
            variation: [at.x + at.y, at.x - at.y],
        };
        let shapes = [
            (Rect::new(-80.0, -120.0, 100.0, 96.0), 130.0, [-80.0, 100.0]),
            (
                Rect::new(-72.0, -72.0, 52.0, 72.0),
                120.0,
                [f32::NEG_INFINITY, 52.0],
            ),
            (
                Rect::new(-42.0, -96.0, 120.0, 96.0),
                130.0,
                [-42.0, f32::INFINITY],
            ),
            (
                Rect::new(-72.0, -72.0, 72.0, 72.0),
                120.0,
                [f32::NEG_INFINITY, f32::INFINITY],
            ),
        ];
        for (inner, reach, [low, high]) in shapes {
            let height = |at: Vec2| 20.0 + (at.x * 0.81 - at.y * 0.24).sin() + at.x * at.y * 0.005;
            let xs: Vec<_> = lines(inner.min.x, inner.max.x, reach)
                .into_iter()
                .filter(|&x| low <= x && x <= high)
                .collect();
            let zs = lines(inner.min.y, inner.max.y, reach);
            let full_heights: Vec<_> = zs
                .iter()
                .flat_map(|&z| xs.iter().map(move |&x| Vec2::new(x, z)))
                .map(height)
                .collect();
            let full = Grid {
                xs: &xs,
                zs: &zs,
                heights: &full_heights,
            }
            .meshes(inner, &surface);
            let sampled = Cell::new(0);
            let optimized_heights = sample_heights(&xs, &zs, inner, &|at| {
                sampled.set(sampled.get() + 1);
                height(at)
            });
            let optimized = Grid {
                xs: &xs,
                zs: &zs,
                heights: &optimized_heights,
            }
            .meshes(inner, &surface);

            assert!(0 < sampled.get() && sampled.get() < full_heights.len());
            assert!(!full.is_empty());
            assert_eq!(full.len(), optimized.len());
            for (full, optimized) in full.iter().zip(&optimized) {
                assert_eq!(full.primitive_topology(), optimized.primitive_topology());
                assert_eq!(full.attributes().count(), optimized.attributes().count());
                for ((expected_attr, expected), (actual_attr, actual)) in
                    full.attributes().zip(optimized.attributes())
                {
                    assert_eq!(expected_attr.id, actual_attr.id);
                    assert_eq!(expected_attr.format, actual_attr.format);
                    assert!(
                        expected.get_bytes() == actual.get_bytes(),
                        "{}",
                        expected_attr.name
                    );
                }
                assert_eq!(
                    full.get_index_buffer_bytes(),
                    optimized.get_index_buffer_bytes()
                );
            }
        }
    }
}
