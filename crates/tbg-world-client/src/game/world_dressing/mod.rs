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
    water::WaterMaterials,
    world_layout::{self, Layout},
};
use crate::scenery::statics::{Placement, StaticProps};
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
    /// Every placement as authored, before the preset thins and shortens vegetation, so a
    /// preset change re-dresses the same region without reading its layout again.
    pristine: Vec<Placement>,
    /// Parent of the static props alone: a preset change replaces it and leaves the rest.
    props_root: Option<Entity>,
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
    hold: Res<super::transit::Hold>,
    mut dressing: ResMut<Dressing>,
    mut props: ResMut<StaticProps>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    water_materials: Res<WaterMaterials>,
) {
    // ADR-0061: the region being left stays dressed until the traveller has dissolved.
    if hold.0 {
        return;
    }
    let key = frame.region_id;
    if key == dressing.region && (dressing.detail == settings.detail || dressing.root.is_some()) {
        if dressing.detail != settings.detail {
            // Only vegetation follows the preset: ground, water, gateways and the map stay.
            retune_props(&mut commands, &mut dressing, &mut props, settings.detail);
        }
        let wanted = terrain.material.as_ref().map(|_| terrain.generation);
        if wanted != dressing.ground_generation
            && let (Some(root), Some(layout)) = (dressing.root, dressing.layout.take())
        {
            let biome = key
                .and_then(|id| catalog.0.region_by_id(id))
                .map_or(tbg_world_core::content::RegionBiome::Frontier, |r| {
                    r.biome()
                });
            for chunk in std::mem::take(&mut dressing.ground) {
                commands.entity(chunk).despawn();
            }
            let ground = Ground::new(&terrain, biome, &mut materials);
            dressing.ground =
                spawn_ground(&mut commands, &mut meshes, &ground, biome, &layout, root);
            dressing.ground_generation = wanted;
            dressing.layout = Some(layout);
        }
        return;
    }
    if let Some(root) = dressing.root.take() {
        commands.entity(root).despawn();
    }
    dressing.props_root = None;
    dressing.pristine.clear();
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
    let biome = region.biome();
    let ground = Ground::new(&terrain, biome, &mut materials);
    dressing.ground = spawn_ground(&mut commands, &mut meshes, &ground, biome, &layout, root);
    dressing.ground_generation = terrain.material.as_ref().map(|_| terrain.generation);
    spawn_water(&mut commands, &mut meshes, &water_materials, &layout, root);
    let passage = materials.add(StandardMaterial {
        base_color: Color::srgba(0.25, 0.81, 0.90, 0.55),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for crossing in region.passages() {
        // ADR-0065: Direct road crossings (e.g. Explorer City <-> Beginners' City) are open roads,
        // never portal monuments and never glowing blue squares.
        if crossing.kind() == tbg_world_core::content::PassageKind::Road {
            continue;
        }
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
    dressing.pristine = std::mem::take(&mut layout.placements);
    commands.insert_resource(super::map::MapSketch::new(&layout, region));
    dressing.layout = Some(layout);
    dressing.root = Some(root);
    retune_props(&mut commands, &mut dressing, &mut props, settings.detail);
}

/// Replace only the static props of the dressed region for `detail`, from the authored
/// placements. Ground, water, passages, gateways and the map are untouched.
fn retune_props(
    commands: &mut Commands,
    dressing: &mut Dressing,
    props: &mut StaticProps,
    detail: super::settings::quality::Detail,
) {
    if let Some(previous) = dressing.props_root.take() {
        commands.entity(previous).despawn();
    }
    dressing.detail = detail;
    props.wind = matches!(
        detail,
        super::settings::quality::Detail::High | super::settings::quality::Detail::Ultra
    );
    let Some(root) = dressing.root else {
        return;
    };
    let props_root = commands
        .spawn((
            Name::new("Static props"),
            Transform::default(),
            Visibility::default(),
            ChildOf(root),
        ))
        .id();
    let mut placements = dressing.pristine.clone();
    super::settings::quality::dress(detail, &mut placements);
    props.replace(placements, Some(props_root));
    dressing.props_root = Some(props_root);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::AssetId, game::settings::quality::Detail, scenery::statics::PropPresentation,
    };
    use bevy::ecs::world::CommandQueue;

    fn cover(count: u32) -> Vec<Placement> {
        (0..count)
            .map(|index| Placement {
                id: AssetId::parse("forest_grass_a").unwrap(),
                transform: Transform::from_xyz(index as f32 * 1.37, 0.0, (index % 13) as f32),
                presentation: PropPresentation {
                    shadows: false,
                    visible_until: Some(40.0),
                },
            })
            .collect()
    }

    /// Run `retune_props` against a world the way the update system would.
    fn retune(world: &mut World, dressing: &mut Dressing, props: &mut StaticProps, detail: Detail) {
        let mut queue = CommandQueue::default();
        retune_props(
            &mut Commands::new(&mut queue, world),
            dressing,
            props,
            detail,
        );
        queue.apply(world);
    }

    #[test]
    fn a_preset_change_replaces_only_the_vegetation_of_the_same_region() {
        let mut world = World::new();
        let root = world.spawn_empty().id();
        let ground = world.spawn(ChildOf(root)).id();
        let water = world.spawn(ChildOf(root)).id();
        let old_props = world.spawn(ChildOf(root)).id();
        let old_part = world.spawn(ChildOf(old_props)).id();
        let mut dressing = Dressing {
            root: Some(root),
            props_root: Some(old_props),
            ground: vec![ground],
            pristine: cover(240),
            ..default()
        };
        let mut props = StaticProps::default();

        retune(&mut world, &mut dressing, &mut props, Detail::Low);

        for kept in [root, ground, water] {
            assert!(
                world.get_entity(kept).is_ok(),
                "{kept:?} must survive a preset change"
            );
        }
        assert!(
            world.get_entity(old_props).is_err(),
            "old props must be replaced"
        );
        assert!(
            world.get_entity(old_part).is_err(),
            "their parts go with them"
        );
        let props_root = dressing.props_root.expect("new props parent");
        assert_ne!(props_root, old_props);
        assert_eq!(
            world.get::<ChildOf>(props_root).map(ChildOf::parent),
            Some(root)
        );
        assert_eq!(props.parent(), Some(props_root));
        assert_eq!(dressing.detail, Detail::Low);
        assert!(!props.wind, "Low keeps the wind off");
        let low = props.pending().len();
        assert!(
            low > 0 && low < 240,
            "Low thins short cover: kept {low} of 240"
        );
        assert!(props.pending().iter().all(|p| {
            p.presentation
                .visible_until
                .is_some_and(|range| (range - 22.0).abs() < 1e-3)
        }));
    }

    #[test]
    fn switching_presets_back_and_forth_never_compounds_the_thinning() {
        let mut world = World::new();
        let root = world.spawn_empty().id();
        let mut dressing = Dressing {
            root: Some(root),
            pristine: cover(240),
            ..default()
        };
        let mut props = StaticProps::default();
        for detail in [Detail::Low, Detail::Medium, Detail::Low, Detail::High] {
            retune(&mut world, &mut dressing, &mut props, detail);
        }
        assert_eq!(
            props.pending().len(),
            240,
            "High restores every authored placement"
        );
        assert!(
            props
                .pending()
                .iter()
                .all(|p| p.presentation.visible_until == Some(40.0))
        );
        assert!(props.wind);
    }
}
