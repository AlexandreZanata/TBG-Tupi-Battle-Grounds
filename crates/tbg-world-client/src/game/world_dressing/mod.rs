//! Builds and replaces the dressed online region (ADR-0024).
//! Rebuilds ground chunks, water planes, passage pads, and shared static props.

mod ground_mesh;
mod water_mesh;

use bevy::prelude::*;
use tbg_world_core::RegionId;

use super::{
    GameCatalog, GameFrame,
    cues::Surface,
    terrain::Terrain,
    water::WaterMaterial,
    world_layout::{self, Layout},
};
use crate::scenery::statics::StaticProps;
use ground_mesh::{Ground, spawn_ground};
use water_mesh::spawn_water;

#[derive(Resource, Default)]
pub(super) struct Dressing {
    detail: super::settings::quality::Detail,
    region: Option<RegionId>,
    root: Option<Entity>,
    /// The layout of the dressed region, kept to rebuild the ground.
    layout: Option<Layout>,
    ground: Vec<Entity>,
    /// The terrain material generation the ground was built with.
    ground_generation: Option<u32>,
}

/// Half-weight distances of the painted wet margin, worn route and plaza edge (ground splat).
const WET_MARGIN_M: f32 = 0.7;
const WORN_PATH_M: f32 = 1.0;
const PLAZA_EDGE_M: f32 = 1.0;

impl Dressing {
    pub(in crate::game) fn height_at(&self, at: Vec2) -> Option<f32> {
        self.layout.as_ref().map(|layout| layout.height(at))
    }

    /// Footprints of the dressed region's buildings, in meters.
    pub(in crate::game) fn buildings(&self) -> &[Rect] {
        self.layout
            .as_ref()
            .map_or(&[], |layout| layout.buildings.as_slice())
    }

    /// Micro-habitats of the dressed region (ENV10), for ambient wildlife and spot ambience.
    pub(in crate::game) fn micro(&self) -> &[world_layout::MicroHabitat] {
        self.layout.as_ref().map_or(&[], |layout| &layout.micro)
    }

    /// Pond areas of the dressed region.
    pub(in crate::game) fn ponds(&self) -> &[Rect] {
        self.layout.as_ref().map_or(&[], |layout| &layout.water)
    }

    /// Signed distance to the nearest pond shore (negative inside the water).
    pub(in crate::game) fn pond_distance(&self, at: Vec2) -> f32 {
        self.ponds()
            .iter()
            .map(|water| world_layout::pond_signed_distance(*water, at))
            .fold(f32::MAX, f32::min)
    }

    /// The ground a foot meets at `at`, from the same layout that paints the terrain.
    pub(in crate::game) fn surface_at(&self, at: Vec2) -> Surface {
        let Some(layout) = self.layout.as_ref() else {
            return Surface::Grass;
        };
        let shore = layout
            .water
            .iter()
            .map(|water| world_layout::pond_signed_distance(*water, at))
            .fold(f32::MAX, f32::min);
        if shore <= 0.0 {
            return Surface::Water;
        }
        if shore <= WET_MARGIN_M {
            return Surface::Mud;
        }
        let plaza = layout
            .plaza
            .is_some_and(|(center, radius)| at.distance(center) < radius - PLAZA_EDGE_M);
        if plaza || layout.path_distance(at) < WORN_PATH_M {
            return Surface::Dirt;
        }
        Surface::Grass
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<super::settings::SettingsState>,
    terrain: Res<Terrain>,
    mut dressing: ResMut<Dressing>,
    mut props: ResMut<StaticProps>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut water_materials: ResMut<Assets<WaterMaterial>>,
) {
    let key = frame.region_id;
    if key == dressing.region && dressing.detail == settings.detail {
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
    dressing.detail = settings.detail;
    props.wind = matches!(
        settings.detail,
        super::settings::quality::Detail::High | super::settings::quality::Detail::Ultra
    );
    let Some(region) = key.and_then(|id| catalog.0.region_by_id(id)) else {
        props.replace(Vec::new(), None);
        return;
    };
    let mut layout = world_layout::build(region, &catalog.0);
    for habitat in &layout.micro {
        // Lets captures and reviewers find each micro-habitat without a debug overlay.
        debug!(?habitat, "micro-habitat");
    }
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
    for crossing in region.passages() {
        if let Some(preset) = super::gateway::style(region, crossing) {
            super::gateway::dress(
                &mut commands,
                &mut layout,
                root,
                preset,
                crossing,
                &catalog.0,
            );
            continue;
        }
        let passage_area = world_layout::rect(crossing.trigger());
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
    super::settings::quality::dress(settings.detail, &mut layout.placements);
    props.replace(std::mem::take(&mut layout.placements), Some(root));
    commands.insert_resource(super::map::MapSketch::new(&layout, region));
    dressing.layout = Some(layout);
    dressing.root = Some(root);
}
