//! Builds and replaces the dressed online region (ADR-0024).
//! Rebuilds ground chunks, water planes, passage pads, and shared static props.

mod far_mesh;
mod ground_mesh;
mod ground_query;
mod prop_profile;
mod seam;
mod skirt_mesh;
mod water_mesh;

use bevy::prelude::*;
use tbg_world_core::{
    RegionId,
    content::{Catalog, PassageKind, RegionDefinition},
};

use super::{
    GameCatalog, GameFrame,
    map::{MapSketch, TacticalMap},
    terrain::Terrain,
    water::WaterMaterials,
    world_layout::{self, Layout},
};
use crate::scenery::{
    canopy::CanopyGroup,
    statics::{Placement, StaticProps},
};
use far_mesh::spawn_far;
use ground_mesh::{Ground, spawn_ground};
use prop_profile::PropProfile;
use water_mesh::spawn_water;

/// A graphics sector prepared before it becomes the authoritative sector.
struct Sector {
    region: RegionId,
    root: Entity,
    offset: Vec2,
    cut: seam::Cut,
    layout: Layout,
    ground: Vec<Entity>,
    /// The active map is a resource; inactive sectors lend their charts to the atlas.
    sketch: Option<MapSketch>,
}

#[derive(Resource, Default)]
pub(super) struct Dressing {
    region: Option<RegionId>,
    root: Option<Entity>,
    sectors: Vec<Sector>,
    portal_effects: Option<Entity>,
    /// The terrain material generation the ground was built with.
    ground_generation: Option<u32>,
    /// Every placement before the preset thins and shortens vegetation, expressed in
    /// the shared scene frame so the prop tree can stay in place through a road crossing.
    pristine: Vec<Placement>,
    profile: PropProfile,
}

impl Dressing {
    pub(super) fn sector_chart(&mut self, region: RegionId) -> Option<&mut MapSketch> {
        self.sectors
            .iter_mut()
            .find(|sector| sector.region == region)?
            .sketch
            .as_mut()
    }

    fn active(&self) -> Option<&Sector> {
        self.sectors
            .iter()
            .find(|sector| Some(sector.region) == self.region)
    }

    /// Return the scenery under a point expressed in the active authority's local frame.
    fn ground_at(&self, at: Vec2) -> Option<(&Sector, Vec2)> {
        let active = self.active()?;
        if active.cut.contains(at.x) {
            return Some((active, at));
        }
        let world = at + active.offset;
        self.sectors
            .iter()
            .find_map(|sector| {
                let local = world - sector.offset;
                sector.cut.contains(local.x).then_some((sector, local))
            })
            .or(Some((active, at)))
    }

    fn activate(
        &mut self,
        commands: &mut Commands,
        next: RegionId,
        catalog: &Catalog,
        map: Option<&mut MapSketch>,
    ) {
        let Some(index) = self.sectors.iter().position(|sector| sector.region == next) else {
            return;
        };
        let previous = self.region.replace(next);
        let sector = &mut self.sectors[index];
        if let Some(root) = self.root {
            commands
                .entity(root)
                .insert(Transform::from_translation(seam::plane(-sector.offset)));
        }
        if let Some(sketch) = sector.sketch.take() {
            if let Some(map) = map {
                let prior = std::mem::replace(map, sketch);
                if let Some(old) = self
                    .sectors
                    .iter_mut()
                    .find(|sector| Some(sector.region) == previous)
                {
                    old.sketch = Some(prior);
                }
            } else {
                commands.insert_resource(sketch);
            }
        }
        if let Some(old) = self.portal_effects.take() {
            commands.entity(old).despawn();
        }
        let sector = &self.sectors[index];
        if let Some(region) = catalog.region_by_id(next) {
            self.portal_effects = active_portals(commands, sector, region, catalog);
        }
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
    mut map: Option<ResMut<MapSketch>>,
    mut atlas: ResMut<TacticalMap>,
    mut canopies: Query<&mut CanopyGroup>,
    children: Query<&Children>,
) {
    // Portal departure and the old authority's road frame stay visible until ready.
    if hold.0 {
        return;
    }
    let key = frame.region_id;
    if key != dressing.region
        && let Some(next) = key
        && dressing.sectors.iter().any(|sector| sector.region == next)
    {
        dressing.activate(&mut commands, next, &catalog.0, map.as_deref_mut());
        let offset = dressing
            .active()
            .map_or(Vec3::ZERO, |sector| seam::plane(-sector.offset));
        let shift = props.set_scene_offset(offset);
        if shift != Vec3::ZERO {
            for mut crown in &mut canopies {
                crown.translate(shift);
            }
        }
    }
    let wanted = terrain.material.as_ref().map(|_| terrain.generation);
    if key == dressing.region {
        let dressing = &mut *dressing;
        if let Some(root) = dressing.root {
            dressing.profile.update(
                &mut commands,
                root,
                &dressing.pristine,
                &mut props,
                settings.detail,
                &children,
            );
        }
        if wanted != dressing.ground_generation {
            for sector in &mut dressing.sectors {
                let Some(region) = catalog.0.region_by_id(sector.region) else {
                    continue;
                };
                for chunk in std::mem::take(&mut sector.ground) {
                    commands.entity(chunk).despawn();
                }
                sector.ground = floor(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &terrain,
                    region,
                    sector,
                );
            }
            dressing.ground_generation = wanted;
        }
        return;
    }
    let departed_arena = dressing
        .region
        .and_then(|region| catalog.0.region_by_id(region))
        .is_some_and(|region| region.arena().is_some());
    if let Some(root) = dressing.root.take() {
        commands.entity(root).despawn();
    }
    dressing.portal_effects = None;
    dressing.profile = PropProfile::default();
    dressing.pristine.clear();
    for sector in &mut dressing.sectors {
        if let Some(sketch) = sector.sketch.as_mut() {
            atlas.retain_remote_chart(&catalog.0, sketch);
        }
    }
    dressing.sectors.clear();
    dressing.ground_generation = wanted;
    dressing.region = None;
    let Some((region_id, region)) = key.and_then(|id| Some((id, catalog.0.region_by_id(id)?)))
    else {
        if departed_arena {
            props.keep_scene_models(&[]);
        }
        props.replace(Vec::new(), None);
        return;
    };
    // Activation below replaces the local resource. Park it before dressing so the
    // new scene can adopt its chart again if the same region is being rebuilt.
    if let Some(sketch) = map.as_deref_mut() {
        atlas.retain_remote_chart(&catalog.0, sketch);
    }
    let root = commands
        .spawn((
            Name::new("Dressed world"),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    dressing.root = Some(root);
    let adjacent = seam::SECTORS
        .into_iter()
        .filter(|key| seam::SECTORS.contains(&region.key()) && *key != region.key())
        .filter_map(|key| Some((catalog.0.region_id(key)?, catalog.0.region(key)?)));
    for (id, definition) in std::iter::once((region_id, region)).chain(adjacent) {
        let mut sector = dress_sector(
            &mut commands,
            &mut meshes,
            &mut materials,
            &water_materials,
            &terrain,
            &catalog.0,
            root,
            id,
            definition,
            atlas.take_remote_chart(id),
        );
        let placements = std::mem::take(&mut sector.layout.placements);
        dressing
            .pristine
            .extend(placements.into_iter().filter_map(|mut prop| {
                let at = prop.transform.translation.xz();
                sector.cut.contains(at.x).then(|| {
                    prop.transform.translation.y +=
                        sector.cut.height(&sector.layout, at) - sector.layout.height(at);
                    prop.transform.translation += seam::plane(sector.offset);
                    prop
                })
            }));
        dressing.sectors.push(sector);
    }
    dressing.activate(&mut commands, region_id, &catalog.0, map.as_deref_mut());
    props.set_scene_offset(seam::plane(-seam::offset(region)));
    let dressing = &mut *dressing;
    // The arena is a separate scene with a measured GPU residency gain. Keep the
    // warm cache for other crossings, including Frozen Desert, where trimming did not reduce VRAM.
    if departed_arena || region.arena().is_some() {
        props.keep_scene_models(&dressing.pristine);
    }
    dressing.profile.start(
        &mut commands,
        root,
        &dressing.pristine,
        &mut props,
        settings.detail,
    );
}

/// Prepare the three joined layouts before travel. Outside the joined roads the scene
/// owns a single layout, using the usual region entrance.
#[allow(clippy::too_many_arguments)]
fn dress_sector(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    water: &WaterMaterials,
    terrain: &Terrain,
    catalog: &Catalog,
    parent: Entity,
    id: RegionId,
    region: &RegionDefinition,
    chart: Option<MapSketch>,
) -> Sector {
    let mut layout = world_layout::build(region, catalog);
    for habitat in &layout.micro {
        debug!(?habitat, "micro-habitat");
    }
    let offset = seam::offset(region);
    let cut = seam::Cut::for_region(region);
    // Keep authored obstacles and properties honest, but remove the procedural wall
    // around the shoulders where it would hide the opposite side of the road.
    layout.placements.retain(|placement| {
        let at = placement.transform.translation.xz();
        !cut.corridor(at) || layout.solids.iter().any(|solid| solid.contains(at))
    });
    let root = commands
        .spawn((
            Name::new(format!("Dressed sector {}", region.key())),
            Transform::from_translation(seam::plane(offset)),
            Visibility::Inherited,
            ChildOf(parent),
        ))
        .id();
    spawn_water(commands, meshes, water, &layout, root);
    spawn_far(
        commands,
        meshes,
        materials,
        region.key(),
        &layout,
        cut,
        root,
    );
    for crossing in region.passages() {
        match crossing.kind() {
            PassageKind::Road => {
                super::gateway::dress_road(commands, &mut layout, root, region, crossing, catalog)
            }
            PassageKind::Portal => {
                if let Some(look) = super::gateway::style(region, crossing) {
                    super::gateway::dress_portal_model(&mut layout, look, crossing);
                }
            }
        }
    }
    let sketch = Some(chart.unwrap_or_else(|| MapSketch::new(&layout, region)));
    let mut sector = Sector {
        region: id,
        root,
        offset,
        cut,
        layout,
        ground: Vec::new(),
        sketch,
    };
    sector.ground = floor(commands, meshes, materials, terrain, region, &sector);
    sector
}

fn floor(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    region: &RegionDefinition,
    sector: &Sector,
) -> Vec<Entity> {
    let biome = region.biome();
    let ground = Ground::new(terrain, biome, materials);
    spawn_ground(
        commands,
        meshes,
        &ground,
        biome,
        &sector.layout,
        sector.cut,
        sector.root,
    )
}

fn active_portals(
    commands: &mut Commands,
    sector: &Sector,
    region: &RegionDefinition,
    catalog: &Catalog,
) -> Option<Entity> {
    let mut portals = region
        .passages()
        .iter()
        .filter_map(|p| Some((p, super::gateway::style(region, p)?)))
        .peekable();
    portals.peek()?;
    let root = commands
        .spawn((
            Name::new("Active portal effects"),
            Transform::default(),
            Visibility::Inherited,
            ChildOf(sector.root),
        ))
        .id();
    for (passage, look) in portals {
        super::gateway::dress_portal_effect(commands, &sector.layout, root, look, passage, catalog);
    }
    Some(root)
}
