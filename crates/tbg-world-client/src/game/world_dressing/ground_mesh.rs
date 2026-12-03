//! Chunked painted terrain mesh and splat-weight builders for dressed regions.

use bevy::{asset::RenderAssetUsages, mesh::Indices, mesh::PrimitiveTopology, prelude::*};

use super::super::{
    terrain::{Terrain, TerrainMaterial},
    world_layout::{Layout, pond_signed_distance, rect_distance, smoothstep},
};
use crate::scenery::ground::{fractal, linear, noise};

/// Graphic chunk edge; unrelated to the server's 32 m AOI cells.
const CHUNK_M: f32 = 24.0;
const STEP_M: f32 = 1.0;
const MARGIN_M: f32 = 14.0;

pub(super) enum Ground {
    Painted(Handle<StandardMaterial>),
    Layered(Handle<TerrainMaterial>),
}

impl Ground {
    pub(super) fn new(terrain: &Terrain, materials: &mut Assets<StandardMaterial>) -> Self {
        match &terrain.material {
            Some(material) => Self::Layered(material.clone()),
            None => Self::Painted(materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.94,
                reflectance: 0.18,
                ..default()
            })),
        }
    }
}

pub(super) fn spawn_ground(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ground: &Ground,
    layout: &Layout,
    root: Entity,
) -> Vec<Entity> {
    let palette = Palette::new();
    let min = layout.bounds.min - MARGIN_M;
    let max = layout.bounds.max + MARGIN_M;
    let first = (min / CHUNK_M).floor().as_ivec2();
    let last = (max / CHUNK_M).ceil().as_ivec2();
    let layered = matches!(ground, Ground::Layered(_));
    let mut chunks = Vec::new();
    for z in first.y..last.y {
        for x in first.x..last.x {
            let origin = Vec2::new(x as f32, z as f32) * CHUNK_M;
            let mesh = meshes.add(chunk_mesh(layout, &palette, origin, layered));
            let mut chunk = commands.spawn((
                Name::new(format!("Ground chunk {x} {z}")),
                Mesh3d(mesh),
                Transform::IDENTITY,
                ChildOf(root),
            ));
            match ground {
                Ground::Painted(material) => chunk.insert(MeshMaterial3d(material.clone())),
                Ground::Layered(material) => chunk.insert(MeshMaterial3d(material.clone())),
            };
            chunks.push(chunk.id());
        }
    }
    chunks
}

/// RGB stores three normalized soil weights. The fourth is their complement.
/// Alpha carries the distance to the route centre for continuous wear across chunks.
fn splat(layout: &Layout, at: Vec2, biome: (f32, f32, f32), contact: f32) -> [f32; 4] {
    let ease = |value: f32| smoothstep(0.0, 1.0, value);
    let patches = fractal(at * 0.11);
    // Weights are sampled every metre, so the edge noise stays above two-metre cells;
    // finer octaves alias into a one-metre sawtooth. The shader adds the fine edge.
    let ragged = (0.6 * noise(at * 0.31) + 0.4 * noise(at * 0.47 + 23.0) - 0.5) * 0.95;
    let route_distance = layout.path_distance(at);
    let path = ease((1.62 - route_distance - ragged) / 1.24);
    let (roost, wallow, den) = biome;
    let wet = layout
        .water
        .iter()
        .map(|water| {
            1.0 - smoothstep(
                -0.25,
                1.65,
                pond_signed_distance(*water, at) + ragged * 0.35,
            )
        })
        .fold(0.0, f32::max);
    let wet = wet.max(wallow * (0.32 + patches * 0.59));
    let under = contact;
    let outside = smoothstep(0.0, 3.0, rect_distance(layout.bounds, at));
    let plaza = layout.plaza.map_or(0.0, |(center, radius)| {
        ease((radius - at.distance(center) - ragged) / 2.0)
    });
    let meadow = layout
        .meadows
        .iter()
        .map(|meadow| 1.0 - smoothstep(-1.0, 1.5, rect_distance(*meadow, at)))
        .fold(0.0, f32::max);
    let patch = ease((patches - 0.6) / 0.25) * 0.55 * (1.0 - meadow);
    let soil = (outside * (0.28 + patches * 0.38))
        .max(under * 0.9)
        .max(patch)
        .max(plaza * 0.35)
        .max(den * 0.84);
    let path = path.max(plaza * 0.88).max(roost * 0.82);
    let grass = (1.0_f32 - soil.max(path).max(wet)).max(0.0) + 0.05;
    let total = grass + soil + path + wet;
    [
        grass / total,
        soil / total,
        path / total,
        (route_distance / 3.0).min(1.0),
    ]
}

struct Palette {
    moss: Vec3,
    grass: Vec3,
    lush: Vec3,
    dry: Vec3,
    soil: Vec3,
    packed: Vec3,
    rock: Vec3,
    litter: Vec3,
    mud: Vec3,
}

impl Palette {
    fn new() -> Self {
        Self {
            moss: linear([52, 78, 44]),
            grass: linear([98, 118, 58]),
            lush: linear([92, 132, 56]),
            dry: linear([134, 128, 76]),
            soil: linear([128, 96, 62]),
            packed: linear([150, 116, 78]),
            rock: linear([104, 98, 86]),
            litter: linear([86, 70, 48]),
            mud: linear([58, 50, 38]),
        }
    }
}

fn paint(layout: &Layout, palette: &Palette, at: Vec2) -> [f32; 4] {
    let patches = fractal(at * 0.11);
    let detail = fractal(at * 0.9 + 31.0);
    let ease = |value: f32| smoothstep(0.0, 1.0, value);
    let mut color = palette
        .moss
        .lerp(palette.grass, ease((patches - 0.35) / 0.4));
    color = color.lerp(palette.dry, ease((detail - 0.62) / 0.3) * 0.55);
    for meadow in &layout.meadows {
        let inside = 1.0 - smoothstep(-2.0, 1.5, rect_distance(*meadow, at) - 0.5);
        color = color.lerp(palette.lush.lerp(palette.grass, detail * 0.5), inside * 0.8);
    }
    // Forest floor under obstacles and beyond the bounds.
    let outside = rect_distance(layout.bounds, at);
    color = color.lerp(
        palette.litter,
        smoothstep(0.0, 3.0, outside) * (0.55 + 0.3 * detail),
    );
    color = color.lerp(palette.rock, smoothstep(5.0, 10.0, outside) * 0.35);
    for solid in &layout.solids {
        let under = 1.0 - smoothstep(0.0, 1.2, rect_distance(*solid, at));
        color = color.lerp(palette.litter.lerp(palette.rock, patches), under * 0.75);
    }
    for water in &layout.water {
        let shore = 1.0 - smoothstep(0.0, 1.8, rect_distance(*water, at));
        color = color.lerp(palette.mud, shore * 0.9);
    }
    // Trails: a worn center, a soft shoulder and a broken grassy edge.
    let ragged = (fractal(at * 0.7) - 0.5) * 0.8;
    let trail = layout.path_distance(at) + ragged;
    let worn = ease((1.6 - trail) / 0.9);
    color = color.lerp(palette.soil.lerp(palette.packed, detail), worn);
    if let Some((center, radius)) = layout.plaza {
        let trampled = ease((radius - at.distance(center) - ragged) / 2.0) * 0.9;
        color = color.lerp(palette.packed.lerp(palette.soil, patches), trampled);
    }
    [color.x, color.y, color.z, 1.0]
}

fn normal_at(layout: &Layout, at: Vec2) -> Vec3 {
    let e = 0.5;
    let dx = layout.height(at + Vec2::X * e) - layout.height(at - Vec2::X * e);
    let dz = layout.height(at + Vec2::Y * e) - layout.height(at - Vec2::Y * e);
    Vec3::new(-dx, 2.0 * e, -dz).normalize()
}

fn chunk_mesh(layout: &Layout, palette: &Palette, origin: Vec2, layered: bool) -> Mesh {
    let cells = (CHUNK_M / STEP_M).round() as u32;
    let side = cells + 1;
    let count = (side * side) as usize;
    let (mut positions, mut normals, mut colors) = (
        Vec::with_capacity(count),
        Vec::with_capacity(count),
        Vec::with_capacity(count),
    );
    let mut fabric = Vec::with_capacity(count);
    let mut variation = Vec::with_capacity(count);
    for row in 0..side {
        for column in 0..side {
            let at = origin + Vec2::new(column as f32, row as f32) * STEP_M;
            positions.push([at.x, layout.height(at), at.y]);
            normals.push(normal_at(layout, at).to_array());
            let biome = layout.ground_biome(at);
            let contact = layout
                .solids
                .iter()
                .map(|area| 1.0 - smoothstep(0.0, 1.85, rect_distance(*area, at)))
                .fold(0.0_f32, f32::max);
            // UV0 carries sediment/basalt exposure and the contact shadow across chunk seams.
            fabric.push([biome.0 - biome.2, contact]);
            variation.push([fractal(at * 0.052 + 11.7), fractal(at * 0.172 + 53.2)]);
            colors.push(if layered {
                splat(layout, at, biome, contact)
            } else {
                let [r, g, b, _] = paint(layout, palette, at);
                let color = Vec3::new(r, g, b)
                    .lerp(palette.rock, biome.0 * 0.55)
                    .lerp(palette.mud, biome.1 * 0.55)
                    .lerp(palette.litter, biome.2 * 0.72);
                [color.x, color.y, color.z, 1.0]
            });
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, fabric)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, variation)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
