//! Chunked painted terrain mesh and splat-weight builders for dressed regions.

use bevy::{
    asset::RenderAssetUsages, light::NotShadowCaster, mesh::Indices, mesh::PrimitiveTopology,
    prelude::*,
};

use super::super::{
    terrain::{Terrain, TerrainMaterial},
    world_layout::{Layout, pond_signed_distance, rect_distance, smoothstep},
};
use super::seam::Cut;
use crate::scenery::ground::{fractal, linear, noise};

/// Graphic chunk edge; unrelated to the server's 32 m AOI cells.
const CHUNK_M: f32 = 24.0;
const STEP_M: f32 = 1.0;
const CHUNK_ROWS: u32 = (CHUNK_M / STEP_M).round() as u32;
const MARGIN_M: f32 = 14.0;

const CONTACT_REACH_M: f32 = 1.85;
const PAINT_REACH_M: f32 = 1.2;
const SOLID_MARGIN_M: f32 = 2.0;
const _: () = assert!(SOLID_MARGIN_M > CONTACT_REACH_M && SOLID_MARGIN_M > PAINT_REACH_M);

#[derive(Clone, Copy)]
struct Chunk {
    origin: Vec2,
    columns: u32,
}

impl Chunk {
    fn clip(origin: Vec2, cut: Cut) -> Option<Self> {
        let [low, high] = cut.range();
        let start = origin.x.max(low);
        let end = (origin.x + CHUNK_M).min(high);
        (end > start).then(|| Self {
            origin: Vec2::new(start, origin.y),
            columns: (end - start).round() as u32,
        })
    }

    fn collect_solids(self, source: &[Rect], solids: &mut Vec<Rect>) {
        let end = self.origin + Vec2::new(self.columns as f32, CHUNK_ROWS as f32) * STEP_M;
        solids.clear();
        // The directional gaps lower-bound rect_distance throughout the sampled chunk.
        // Preserve source order because the paint blends the remaining solids in order.
        solids.extend(source.iter().copied().filter(|area| {
            let gap = (area.min - end).max(self.origin - area.max);
            !gap.cmpgt(Vec2::splat(SOLID_MARGIN_M)).any()
        }));
    }
}

pub(super) enum Ground {
    Painted(Handle<StandardMaterial>),
    Layered(Handle<TerrainMaterial>),
}

impl Ground {
    pub(super) fn new(
        terrain: &Terrain,
        biome: tbg_world_core::content::RegionBiome,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        match terrain.material_for(biome) {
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
    biome: tbg_world_core::content::RegionBiome,
    layout: &Layout,
    cut: Cut,
    root: Entity,
) -> Vec<Entity> {
    let palette = Palette::for_biome(biome);
    let min = layout.bounds.min - MARGIN_M;
    let max = layout.bounds.max + MARGIN_M;
    let first = (min / CHUNK_M).floor().as_ivec2();
    let last = (max / CHUNK_M).ceil().as_ivec2();
    let layered = matches!(ground, Ground::Layered(_));
    let [low, high] = cut.range();
    let mut chunks = Vec::new();
    let mut attach = |commands: &mut Commands, mesh: Handle<Mesh>, name: String, shadow: bool| {
        let mut chunk = commands.spawn((
            Name::new(name),
            Mesh3d(mesh),
            Transform::IDENTITY,
            ChildOf(root),
        ));
        match ground {
            Ground::Painted(material) => chunk.insert(MeshMaterial3d(material.clone())),
            Ground::Layered(material) => chunk.insert(MeshMaterial3d(material.clone())),
        };
        if !shadow {
            chunk.insert(NotShadowCaster);
        }
        chunks.push(chunk.id());
    };
    let mut solids = Vec::new();
    for z in first.y..last.y {
        for x in first.x..last.x {
            let origin = Vec2::new(x as f32, z as f32) * CHUNK_M;
            let Some(chunk) = Chunk::clip(origin, cut) else {
                continue;
            };
            chunk.collect_solids(&layout.solids, &mut solids);
            let mesh = meshes.add(chunk_mesh(
                layout,
                &palette,
                chunk,
                cut,
                layered,
                super::skirt_mesh::rock_sign(biome),
                &solids,
            ));
            attach(commands, mesh, format!("Ground chunk {x} {z}"), true);
        }
    }
    // ADR-0068 MID layer: the skirt continues the same ground out to the fog.
    let (min, max) = (first.as_vec2() * CHUNK_M, last.as_vec2() * CHUNK_M);
    let inner = Rect::from_corners(
        Vec2::new(min.x.max(low), min.y),
        Vec2::new(max.x.min(high), max.y),
    );
    let pieces =
        super::skirt_mesh::pieces(layout, inner, cut, layered, palette.rock, biome, |at| {
            paint(layout, &palette, &layout.solids, at)
        });
    for (index, piece) in pieces.into_iter().enumerate() {
        attach(
            commands,
            meshes.add(piece),
            format!("Ground skirt {index}"),
            false,
        );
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
    // An arena's packed sand (pure path ground, worn faintly along the duel lanes) and the
    // trodden earth under its stands: no turf inside a coliseum.
    let (sand, ring, wear) = match &layout.arena {
        Some(arena) => (
            arena.sand(at, ragged),
            arena.ring(at, ragged),
            route_distance.min(arena.lane_wear(at)),
        ),
        None => (0.0, 0.0, route_distance),
    };
    let (soil, wet) = (soil.max(ring * 0.6) * (1.0 - sand), wet * (1.0 - sand));
    let path = path
        .max(plaza * 0.88)
        .max(roost * 0.82)
        .max(sand)
        .max(ring * 0.45);
    let open = (1.0 - sand) * (1.0 - ring);
    let grass = ((1.0_f32 - soil.max(path).max(wet)).max(0.0) + 0.05) * open;
    let total = grass + soil + path + wet;
    [
        grass / total,
        soil / total,
        path / total,
        (wear / 3.0).min(1.0),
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
    fn for_biome(biome: tbg_world_core::content::RegionBiome) -> Self {
        use tbg_world_core::content::RegionBiome;
        match biome {
            RegionBiome::Frontier => Self {
                moss: linear([52, 78, 44]),
                grass: linear([98, 118, 58]),
                lush: linear([92, 132, 56]),
                dry: linear([134, 128, 76]),
                soil: linear([128, 96, 62]),
                packed: linear([150, 116, 78]),
                rock: linear([104, 98, 86]),
                litter: linear([86, 70, 48]),
                mud: linear([58, 50, 38]),
            },
            RegionBiome::Scorched => Self {
                moss: linear([44, 38, 36]),
                grass: linear([58, 48, 44]),
                lush: linear([72, 52, 42]),
                dry: linear([96, 66, 48]),
                soil: linear([68, 52, 44]),
                packed: linear([84, 64, 52]),
                rock: linear([46, 44, 48]),
                litter: linear([38, 34, 34]),
                mud: linear([92, 44, 24]),
            },
            RegionBiome::SandDesert => Self {
                moss: linear([188, 152, 92]),
                grass: linear([214, 174, 108]),
                lush: linear([198, 162, 98]),
                dry: linear([228, 192, 124]),
                soil: linear([176, 136, 84]),
                packed: linear([196, 156, 98]),
                rock: linear([156, 122, 86]),
                litter: linear([164, 128, 82]),
                mud: linear([138, 114, 78]),
            },
            RegionBiome::FrozenDesert => Self {
                moss: linear([194, 212, 224]),
                grass: linear([224, 234, 242]),
                lush: linear([212, 226, 238]),
                dry: linear([236, 242, 248]),
                soil: linear([158, 178, 196]),
                packed: linear([174, 194, 210]),
                rock: linear([112, 128, 146]),
                litter: linear([146, 166, 184]),
                mud: linear([124, 156, 182]),
            },
        }
    }
}

fn paint(layout: &Layout, palette: &Palette, solids: &[Rect], at: Vec2) -> [f32; 4] {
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
    for solid in solids {
        let under = 1.0 - smoothstep(0.0, PAINT_REACH_M, rect_distance(*solid, at));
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
    if let Some(arena) = &layout.arena {
        // Warm ochre sand, a shade lighter than the plaza's dirt; darker along the lanes.
        let sand = palette.packed.lerp(palette.dry, 0.35 + 0.2 * detail) * 1.08;
        let lane = 1.0 - smoothstep(0.6, 2.0, arena.lane_wear(at));
        color = color.lerp(
            sand.lerp(palette.packed, lane * 0.45),
            arena.sand(at, ragged),
        );
        let earth = palette.packed.lerp(palette.soil, 0.5 + 0.3 * patches);
        color = color.lerp(earth, arena.ring(at, ragged));
    }
    [color.x, color.y, color.z, 1.0]
}

fn chunk_mesh(
    layout: &Layout,
    palette: &Palette,
    chunk: Chunk,
    cut: Cut,
    layered: bool,
    rock_sign: f32,
    solids: &[Rect],
) -> Mesh {
    let Chunk { origin, columns } = chunk;
    let rows = CHUNK_ROWS;
    let width = columns + 1;
    let count = (width * (rows + 1)) as usize;
    let (mut positions, mut normals, mut colors) = (
        Vec::with_capacity(count),
        Vec::with_capacity(count),
        Vec::with_capacity(count),
    );
    let mut fabric = Vec::with_capacity(count);
    let mut variation = Vec::with_capacity(count);
    for row in 0..=rows {
        for column in 0..=columns {
            let at = origin + Vec2::new(column as f32, row as f32) * STEP_M;
            positions.push([at.x, cut.height(layout, at), at.y]);
            normals.push(cut.normal(layout, at).to_array());
            let biome = layout.ground_biome(at);
            let contact = solids
                .iter()
                .map(|area| 1.0 - smoothstep(0.0, CONTACT_REACH_M, rect_distance(*area, at)))
                .fold(0.0_f32, f32::max);
            // UV0 carries sediment/basalt exposure and the contact shadow across chunk seams.
            fabric.push([
                biome.0 - biome.2 + rock_sign * super::skirt_mesh::slope_rock(layout, at),
                contact,
            ]);
            variation.push([fractal(at * 0.052 + 11.7), fractal(at * 0.172 + 53.2)]);
            colors.push(if layered {
                splat(layout, at, biome, contact)
            } else {
                let [r, g, b, _] = paint(layout, palette, solids, at);
                let color = Vec3::new(r, g, b)
                    .lerp(palette.rock, biome.0 * 0.55)
                    .lerp(palette.mud, biome.1 * 0.55)
                    .lerp(palette.litter, biome.2 * 0.72);
                [color.x, color.y, color.z, 1.0]
            });
        }
    }
    let mut indices = Vec::with_capacity((columns * rows * 6) as usize);
    for row in 0..rows {
        for column in 0..columns {
            let a = row * width + column;
            let (b, c, d) = (a + 1, a + width, a + width + 1);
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

#[cfg(test)]
#[path = "ground_tests.rs"]
mod tests;
