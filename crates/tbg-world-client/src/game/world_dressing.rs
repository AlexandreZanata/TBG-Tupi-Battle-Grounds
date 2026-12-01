//! Builds and replaces the dressed online region (ADR-0024): painted ground
//! chunks with rising banks, water, passage pads and the shared-instance
//! props of `world_layout`. Presentation only; collision stays authored.

use bevy::{
    asset::RenderAssetUsages, light::NotShadowCaster, mesh::Indices, mesh::PrimitiveTopology,
    prelude::*,
};
use tbg_world_core::preview_region_key;

use super::{
    GameCatalog, GameFrame,
    terrain::{Terrain, TerrainMaterial},
    water::{self, WaterMaterial},
    world_layout::{self, Layout, pond_signed_distance, rect, rect_distance, smoothstep},
};
use crate::scenery::{
    ground::{fractal, linear},
    statics::StaticProps,
};

/// Graphic chunk edge; unrelated to the server's 32 m AOI cells.
const CHUNK_M: f32 = 24.0;
const STEP_M: f32 = 1.0;
const MARGIN_M: f32 = 14.0;

#[derive(Resource, Default)]
pub(super) struct Dressing {
    region: Option<&'static str>,
    root: Option<Entity>,
    /// The layout of the dressed region, kept to rebuild the ground.
    layout: Option<Layout>,
    ground: Vec<Entity>,
    /// The terrain material generation the ground was built with.
    ground_generation: Option<u32>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    terrain: Res<Terrain>,
    mut dressing: ResMut<Dressing>,
    mut props: ResMut<StaticProps>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut water_materials: ResMut<Assets<WaterMaterial>>,
) {
    let key = frame.region_id.and_then(preview_region_key);
    if key == dressing.region {
        let wanted = terrain.material.as_ref().map(|_| terrain.generation);
        if wanted != dressing.ground_generation
            && let (Some(root), Some(layout)) = (dressing.root, dressing.layout.take())
        {
            for chunk in std::mem::take(&mut dressing.ground) {
                commands.entity(chunk).despawn();
            }
            let ground = Ground::new(&terrain, &mut materials);
            dressing.ground = spawn_ground(&mut commands, &mut meshes, &ground, &layout, root);
            dressing.ground_generation = wanted;
            dressing.layout = Some(layout);
        }
        return;
    }
    if let Some(root) = dressing.root.take() {
        commands.entity(root).despawn();
    }
    dressing.region = key;
    let Some(region) = key.and_then(|key| catalog.0.region(key)) else {
        props.replace(Vec::new(), None);
        return;
    };
    let mut layout = world_layout::build(region, &catalog.0);
    let root = commands
        .spawn((
            Name::new("Dressed region"),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    let ground = Ground::new(&terrain, &mut materials);
    dressing.ground = spawn_ground(&mut commands, &mut meshes, &ground, &layout, root);
    dressing.ground_generation = terrain.material.as_ref().map(|_| terrain.generation);
    spawn_water(
        &mut commands,
        &mut meshes,
        &mut water_materials,
        &layout,
        root,
    );
    let passage = materials.add(StandardMaterial {
        base_color: Color::srgba(0.25, 0.81, 0.90, 0.55),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for passage_area in region
        .passages()
        .iter()
        .map(|passage| rect(passage.trigger()))
    {
        let center = passage_area.center();
        commands.spawn((
            Mesh3d(
                meshes.add(
                    Plane3d::default()
                        .mesh()
                        .size(passage_area.width(), passage_area.height()),
                ),
            ),
            MeshMaterial3d(passage.clone()),
            Transform::from_xyz(center.x, 0.02, center.y),
            ChildOf(root),
        ));
    }
    props.replace(std::mem::take(&mut layout.placements), Some(root));
    commands.insert_resource(super::minimap::MapSketch::new(&layout, region));
    dressing.layout = Some(layout);
    dressing.root = Some(root);
}

/// The ground's material: splat-mapped layers when a terrain proposal is
/// ready, otherwise one vertex-colored material with the painted palette.
enum Ground {
    Painted(Handle<StandardMaterial>),
    Layered(Handle<TerrainMaterial>),
}

impl Ground {
    fn new(terrain: &Terrain, materials: &mut Assets<StandardMaterial>) -> Self {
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

fn spawn_ground(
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

/// Layer weights (grass, forest soil, dirt path, wet soil) at a point; the
/// shader sharpens them with each layer's height.
fn splat(layout: &Layout, at: Vec2) -> [f32; 4] {
    let ease = |value: f32| smoothstep(0.0, 1.0, value);
    let patches = fractal(at * 0.11);
    let ragged = (fractal(at * 0.65) - 0.5) * 0.95;
    let path = ease((1.62 - layout.path_distance(at) - ragged) / 0.85);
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
    let under = layout
        .solids
        .iter()
        .map(|solid| 1.0 - smoothstep(0.0, 1.8, rect_distance(*solid, at)))
        .fold(0.0, f32::max);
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
    let soil = outside.max(under * 0.9).max(patch).max(plaza * 0.35);
    let path = path.max(plaza * 0.88);
    let grass = (1.0 - soil.max(path).max(wet)).max(0.0) + 0.05;
    let total = grass + soil + path + wet;
    [grass / total, soil / total, path / total, wet / total]
}

fn spawn_water(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<WaterMaterial>,
    layout: &Layout,
    root: Entity,
) {
    let water = materials.add(water::pond_material());
    for area in &layout.water {
        let center = area.center();
        commands.spawn((
            Name::new("Pond"),
            Mesh3d(meshes.add(organic_pond_mesh(*area))),
            MeshMaterial3d(water.clone()),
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
            let rim = world_layout::pond_rim_offset(center, rx, rz, angle);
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
    for row in 0..side {
        for column in 0..side {
            let at = origin + Vec2::new(column as f32, row as f32) * STEP_M;
            positions.push([at.x, layout.height(at), at.y]);
            normals.push(normal_at(layout, at).to_array());
            colors.push(if layered {
                splat(layout, at)
            } else {
                paint(layout, palette, at)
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
