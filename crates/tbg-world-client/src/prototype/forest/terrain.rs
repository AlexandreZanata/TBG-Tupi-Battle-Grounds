//! Chunked, smooth-shaded ground with painted trail, clearing and slopes (SR05).
//!
//! The ground is presentation only: collision stays in `Forest::walkable`.
//! Each chunk is its own mesh so the renderer can cull it; chunk edges share
//! heights and analytic normals, so neighbors meet without seams (SR06
//! groundwork, docs/sr/phases/SR06-CHUNKS-AND-STREAMING.md).

use bevy::{asset::RenderAssetUsages, mesh::Indices, mesh::PrimitiveTopology, prelude::*};

use super::{Forest, distance_to_path, ease};

/// Graphic chunk edge; unrelated to the server's 32 m AOI cells.
pub(super) const CHUNK_M: f32 = 24.0;
const STEP_M: f32 = 1.0;
const MARGIN_M: f32 = 8.0;

type Tint = [f32; 4];

fn linear(rgb: [u8; 3]) -> Vec3 {
    let color = Color::srgb_u8(rgb[0], rgb[1], rgb[2]).to_linear();
    Vec3::new(color.red, color.green, color.blue)
}

/// Smooth value noise in [0, 1] from an integer hash; deterministic everywhere.
pub(super) fn noise(at: Vec2) -> f32 {
    let cell = at.floor();
    let fraction = at - cell;
    let smooth = fraction * fraction * (Vec2::splat(3.0) - 2.0 * fraction);
    let corner = |dx: f32, dz: f32| hash(cell + Vec2::new(dx, dz));
    let bottom = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * smooth.x;
    let top = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * smooth.x;
    bottom + (top - bottom) * smooth.y
}

fn hash(cell: Vec2) -> f32 {
    let mut value = (cell.x as i32 as u32).wrapping_mul(0x8da6_b343)
        ^ (cell.y as i32 as u32).wrapping_mul(0xd816_3841);
    value ^= value >> 13;
    value = value.wrapping_mul(0x85eb_ca6b);
    value ^= value >> 16;
    (value & 0x00ff_ffff) as f32 / 16_777_215.0
}

pub(super) fn fractal(at: Vec2) -> f32 {
    0.55 * noise(at) + 0.30 * noise(at * 2.03 + 17.0) + 0.15 * noise(at * 4.1 - 9.0)
}

struct Palette {
    moss: Vec3,
    grass: Vec3,
    dry: Vec3,
    soil: Vec3,
    packed: Vec3,
    rock: Vec3,
    litter: Vec3,
}

impl Palette {
    fn new() -> Self {
        Self {
            moss: linear([52, 78, 44]),
            grass: linear([98, 118, 58]),
            dry: linear([134, 128, 76]),
            soil: linear([128, 96, 62]),
            packed: linear([150, 116, 78]),
            rock: linear([104, 98, 86]),
            litter: linear([86, 70, 48]),
        }
    }
}

fn paint(forest: &Forest, palette: &Palette, at: Vec2, normal: Vec3) -> Tint {
    let patches = fractal(at * 0.11);
    let detail = fractal(at * 0.9 + 31.0);
    let mut color = palette
        .moss
        .lerp(palette.grass, ease((patches - 0.35) / 0.4));
    color = color.lerp(palette.dry, ease((detail - 0.62) / 0.3) * 0.55);
    // Leaf litter gathers under the groves.
    let shade = forest.canopy_cover(at);
    color = color.lerp(palette.litter, shade * (0.2 + 0.25 * detail));
    let slope = 1.0 - normal.y;
    color = color.lerp(palette.rock, ease((slope - 0.10) / 0.18) * 0.8);
    let edge = ease((at.abs().max_element() - forest.half_extent() + 5.0) / 7.0);
    color = color.lerp(palette.rock * 0.8, edge * 0.5);
    // Trail: a worn center, a soft shoulder and a broken grassy edge.
    let ragged = (fractal(at * 0.7) - 0.5) * 0.9;
    let width = forest.trail_half_width();
    let trail = distance_to_path(forest.trail(), at) + ragged;
    let worn = ease((width * 1.05 - trail) / (width * 0.55));
    color = color.lerp(palette.soil.lerp(palette.packed, detail), worn);
    // The training clearing is trampled loam around the totem.
    let clearing = at.distance(forest.clearing_center()) + ragged * 0.8;
    let trampled = ease((forest.clearing_radius() * 0.95 - clearing) / 2.2) * 0.85;
    color = color.lerp(palette.packed.lerp(palette.soil, patches), trampled);
    [color.x, color.y, color.z, 1.0]
}

fn normal_at(forest: &Forest, at: Vec2) -> Vec3 {
    let e = 0.5;
    let dx = forest.height(at.x + e, at.y) - forest.height(at.x - e, at.y);
    let dz = forest.height(at.x, at.y + e) - forest.height(at.x, at.y - e);
    Vec3::new(-dx, 2.0 * e, -dz).normalize()
}

fn chunk_mesh(forest: &Forest, palette: &Palette, origin: Vec2) -> Mesh {
    let cells = (CHUNK_M / STEP_M).round() as u32;
    let side = cells + 1;
    let mut positions = Vec::with_capacity((side * side) as usize);
    let mut normals = Vec::with_capacity(positions.capacity());
    let mut colors = Vec::with_capacity(positions.capacity());
    for row in 0..side {
        for column in 0..side {
            let at = origin + Vec2::new(column as f32, row as f32) * STEP_M;
            let normal = normal_at(forest, at);
            positions.push([at.x, forest.height(at.x, at.y), at.y]);
            normals.push(normal.to_array());
            colors.push(paint(forest, palette, at, normal));
        }
    }
    let mut indices = Vec::with_capacity((cells * cells * 6) as usize);
    for row in 0..cells {
        for column in 0..cells {
            let a = row * side + column;
            let (b, c, d) = (a + 1, a + side, a + side + 1);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// Ground chunks covering the map and its border margin, keyed by chunk index.
pub(super) fn chunks(forest: &Forest) -> Vec<(IVec2, Mesh)> {
    let palette = Palette::new();
    let reach = forest.half_extent() + MARGIN_M;
    let first = (-reach / CHUNK_M).floor() as i32;
    let last = (reach / CHUNK_M).ceil() as i32 - 1;
    let mut result = Vec::new();
    for z in first..=last {
        for x in first..=last {
            let origin = Vec2::new(x as f32, z as f32) * CHUNK_M;
            result.push((IVec2::new(x, z), chunk_mesh(forest, &palette, origin)));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_bounded_and_deterministic() {
        for step in 0..200 {
            let at = Vec2::new(step as f32 * 0.37 - 30.0, step as f32 * -0.21 + 12.0);
            let value = fractal(at);
            assert!((0.0..=1.0).contains(&value));
            assert_eq!(value, fractal(at));
        }
    }

    #[test]
    fn neighboring_chunks_share_their_edge_heights() {
        let forest = Forest::load().unwrap();
        let chunks = chunks(&forest);
        assert!(chunks.len() >= 16);
        let edge = Vec2::new(CHUNK_M, 3.0);
        let left = forest.height(edge.x - 1e-4, edge.y);
        let right = forest.height(edge.x + 1e-4, edge.y);
        assert!((left - right).abs() < 1e-3);
    }
}
