//! Static props as shared mesh instances (PERF02), for the prototype forest
//! and the online regions (ADR-0024).
//!
//! Each registry model is loaded once. Every placement becomes one entity per
//! mesh primitive holding the model's shared mesh and material handles, so the
//! renderer batches all copies and no scene hierarchy, animation player or
//! per-instance asset state exists for scenery. Models still resolve by
//! registry ID (C014); the registry path is the only file location used.
//!
//! Material labels (ENV03, [`super::botany`]) decide which primitives sway and which canopy
//! primitives may clear the chase camera; one [`super::canopy::CanopyGroup`] per plant ties
//! the canopy of every LOD level to a single fade state.

use std::collections::HashMap;

use bevy::{
    asset::AssetPath,
    camera::{
        primitives::{Aabb, MeshAabb},
        visibility::{NoAutoAabb, VisibilityRange},
    },
    gltf::{Gltf, GltfMesh, GltfNode},
    light::NotShadowCaster,
    math::Vec3A,
    prelude::*,
};

use super::botany::Label;
use crate::assets::{AssetCatalog, AssetId};

/// Presentation policy for one prop: shadows and the distance it stays drawn.
#[derive(Clone, Copy)]
pub(crate) struct PropPresentation {
    pub(crate) shadows: bool,
    pub(crate) visible_until: Option<f32>,
}

pub(crate) struct Placement {
    pub(crate) id: AssetId,
    pub(crate) transform: Transform,
    pub(crate) presentation: PropPresentation,
}

#[derive(Clone)]
struct Part {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    transform: Transform,
    label: Label,
}

#[derive(Resource, Default)]
pub(crate) struct StaticProps {
    pending: Vec<Placement>,
    models: HashMap<AssetId, Vec<Handle<Gltf>>>,
    parts: HashMap<AssetId, Vec<Vec<Part>>>,
    shapes: HashMap<AssetId, Shape>,
    wind_materials: HashMap<
        (Handle<StandardMaterial>, Option<super::botany::Wind>),
        Handle<super::wind::Foliage>,
    >,
    pub(crate) wind: bool,
    /// Spawned parts become children of this entity, so a scene can be removed at once.
    parent: Option<Entity>,
}

impl StaticProps {
    /// True once every placement is on screen.
    pub(crate) fn settled(&self) -> bool {
        self.pending.is_empty()
    }

    pub(crate) fn new(pending: Vec<Placement>) -> Self {
        Self {
            pending,
            ..default()
        }
    }

    /// Replace the pending placements; loaded models stay shared.
    pub(crate) fn replace(&mut self, pending: Vec<Placement>, parent: Option<Entity>) {
        self.pending = pending;
        self.parent = parent;
    }
}

/// Start loading each distinct model once the registry is known.
pub(crate) fn load(
    catalog: Res<AssetCatalog>,
    server: Res<AssetServer>,
    mut props: ResMut<StaticProps>,
) {
    let Some(registry) = catalog.registry() else {
        return;
    };
    if props.pending.is_empty() {
        return;
    }
    let StaticProps {
        pending, models, ..
    } = &mut *props;
    // A placement whose model is not registered can never spawn: drop it once, with one
    // warning per ID, so the region still settles and the log stays readable.
    let mut missing = std::collections::BTreeSet::new();
    pending.retain(|placement| {
        let known = registry.get(&placement.id).is_some();
        if !known {
            missing.insert(placement.id.to_string());
        }
        known
    });
    for id in missing {
        warn!("Static prop {id} is not in the asset registry");
    }
    for placement in pending.iter() {
        if models.contains_key(&placement.id) {
            continue;
        }
        let Some(entry) = registry.get(&placement.id) else {
            continue;
        };
        if !entry.lods.is_empty() {
            let levels = entry
                .lods
                .iter()
                .map(|lod| server.load(lod.path.clone()))
                .collect();
            models.insert(placement.id.clone(), levels);
        }
    }
}

/// Spawn every placement whose model has finished loading.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn(
    mut commands: Commands,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    meshes: Res<Assets<GltfMesh>>,
    nodes: Res<Assets<GltfNode>>,
    mesh_data: Res<Assets<Mesh>>,
    standards: Res<Assets<StandardMaterial>>,
    mut foliage: Option<ResMut<Assets<super::wind::Foliage>>>,
    mut props: ResMut<StaticProps>,
) {
    if props.pending.is_empty() {
        return;
    }
    let StaticProps {
        models,
        parts: resolved,
        shapes,
        ..
    } = &mut *props;
    for (id, levels) in models.iter() {
        if resolved.contains_key(id) {
            continue;
        }
        let groups: Option<Vec<_>> = levels
            .iter()
            .map(|level| {
                gltfs
                    .get(level)
                    .and_then(|g| parts(g, &meshes, &nodes, &server))
            })
            .collect();
        if let Some(groups) = groups
            && let Some(shape) = Shape::of(&groups[0], &mesh_data)
        {
            shapes.insert(id.clone(), shape);
            resolved.insert(id.clone(), groups);
        }
    }
    let StaticProps {
        pending,
        parts,
        shapes,
        parent,
        wind,
        wind_materials,
        ..
    } = &mut *props;
    let (wind_on, has_foliage) = (*wind, foliage.is_some());
    pending.retain(|placement| {
        let (Some(levels), Some(shape)) = (parts.get(&placement.id), shapes.get(&placement.id))
        else {
            return true;
        };
        let legacy = legacy_wind(placement.id.as_str());
        let sway = |part: &Part| {
            wind_on
                && part
                    .label
                    .wind
                    .or(legacy)
                    .and_then(super::botany::Wind::shader_parameters)
                    .is_some()
        };
        let extended = |part: &Part| has_foliage && (sway(part) || part.label.canopy);
        if levels
            .iter()
            .flatten()
            .any(|part| extended(part) && !standards.contains(&part.material))
        {
            return true;
        }
        let fading = has_foliage && shape.canopy.is_some();
        let group = fading.then(|| commands.spawn_empty().id());
        let mut members = Vec::new();
        for (level, part) in levels
            .iter()
            .enumerate()
            .flat_map(|(level, group)| group.iter().map(move |part| (level, part)))
        {
            let mut entity = commands.spawn((
                Mesh3d(part.mesh.clone()),
                placement.transform * part.transform,
            ));
            if extended(part)
                && let Some(store) = foliage.as_deref_mut()
                && let Some(base) = standards.get(&part.material)
            {
                let class = part.label.wind.or(legacy).filter(|_| wind_on);
                let handle = wind_materials
                    .entry((part.material.clone(), class))
                    .or_insert_with(|| store.add(foliage_material(base, class)))
                    .clone();
                entity.insert(MeshMaterial3d(handle.clone()));
                if part.label.canopy && group.is_some() {
                    members.push((entity.id(), handle));
                }
                if let Some(bounds) =
                    class.and_then(|class| swaying_bounds(part, class, &mesh_data))
                {
                    entity.insert((bounds, NoAutoAabb));
                }
            } else {
                entity.insert(MeshMaterial3d(part.material.clone()));
            }
            if !placement.presentation.shadows {
                entity.insert(NotShadowCaster);
            }
            if let Some(parent) = *parent {
                entity.insert(ChildOf(parent));
            }
            if let Some(range) =
                lod_range(level, levels.len(), placement.presentation.visible_until)
            {
                entity.insert(range);
            }
        }
        if let (Some(group), Some(bounds)) = (group, shape.canopy) {
            let t = &placement.transform;
            let trunk = shape
                .trunk
                .map(|(radius, height)| super::canopy::Trunk {
                    base: t.translation,
                    height: height * t.scale.y,
                    radius: radius * t.scale.x.max(t.scale.z),
                })
                .filter(|trunk| trunk.radius >= super::canopy::MIN_BLOCKING_TRUNK_M);
            let mut entity = commands.entity(group);
            entity.insert(super::canopy::CanopyGroup::new(bounds, t, trunk, members));
            if let Some(parent) = *parent {
                entity.insert(ChildOf(parent));
            }
        }
        false
    });
}

/// Wind for models published before ENV03 labels existed; their canopy never fades.
fn legacy_wind(id: &str) -> Option<super::botany::Wind> {
    use super::botany::Wind;
    Some(match id {
        "forest_grass_a" | "forest_flower_a" => Wind::Grass,
        "forest_reed_a" => Wind::Horsetail,
        "forest_fern_a" => Wind::Fern,
        "forest_tree_fern_a" => Wind::Palm,
        "forest_shrub_a" => Wind::Shrub,
        "forest_cecropia_a" | "forest_tree_a" | "forest_tree_b" => Wind::Tree,
        "forest_parana_pine_a" => Wind::Conifer,
        _ => return None,
    })
}

fn foliage_material(
    base: &StandardMaterial,
    class: Option<super::botany::Wind>,
) -> super::wind::Foliage {
    let (flex, motion) = class
        .and_then(super::botany::Wind::shader_parameters)
        .unwrap_or((Vec4::ZERO, Vec4::ZERO));
    super::wind::Foliage {
        base: base.clone(),
        extension: super::wind::Breeze {
            flex,
            camera_fade: Vec4::ZERO,
            motion,
        },
    }
}

/// Culling bounds that contain the bent mesh: sway moves leaves up to this far.
fn swaying_bounds(part: &Part, class: super::botany::Wind, meshes: &Assets<Mesh>) -> Option<Aabb> {
    let (flex, motion) = class.shader_parameters()?;
    let mut aabb = meshes.get(&part.mesh)?.get_aabb()?;
    let reach = (flex.x.abs() + flex.y.abs() + motion.y) * 1.5;
    aabb.half_extents += Vec3A::splat(reach);
    Some(aabb)
}

/// Model-level facts read once from the labels of LOD0.
#[derive(Clone, Copy, Default)]
struct Shape {
    /// Model-space box around every canopy primitive, if the model has fadeable canopy.
    canopy: Option<(Vec3, Vec3)>,
    /// Main trunk radius and height at scale 1, from the woody material.
    trunk: Option<(f32, f32)>,
}

impl Shape {
    /// `None` until every canopy mesh of LOD0 has loaded.
    fn of(lod0: &[Part], meshes: &Assets<Mesh>) -> Option<Self> {
        let mut canopy: Option<(Vec3, Vec3)> = None;
        for part in lod0.iter().filter(|part| part.label.canopy) {
            let aabb = meshes.get(&part.mesh)?.get_aabb()?;
            let (min, max) = (Vec3::from(aabb.min()), Vec3::from(aabb.max()));
            for corner in (0..8).map(|i| {
                Vec3::new(
                    if i & 1 == 0 { min.x } else { max.x },
                    if i & 2 == 0 { min.y } else { max.y },
                    if i & 4 == 0 { min.z } else { max.z },
                )
            }) {
                let p = part.transform.transform_point(corner);
                canopy = Some(canopy.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))));
            }
        }
        let trunk = lod0.iter().find_map(|part| part.label.trunk);
        Some(Self { canopy, trunk })
    }
}

/// Adjacent mesh levels crossfade in the same interval. The first tier retains
/// the original 28–35 m transition, with a second transition for city buildings.
fn lod_range(level: usize, count: usize, visible_until: Option<f32>) -> Option<VisibilityRange> {
    if count == 1 && visible_until.is_none() {
        return None;
    }
    let cutoff = visible_until.unwrap_or(134.0);
    let step = 28.0_f32.min((cutoff - 7.).max(1.) / count as f32);
    let transition = |level: usize| {
        let near = step * level as f32;
        near..near + 7.0_f32.min(step * 0.5)
    };
    Some(VisibilityRange {
        start_margin: if level == 0 {
            0.0..0.0
        } else {
            transition(level)
        },
        end_margin: if level + 1 == count {
            (cutoff - 6.).max(0.)..cutoff
        } else {
            transition(level + 1)
        },
        use_aabb: false,
    })
}

/// Mesh primitives of a loaded model with their node transforms in model space.
fn parts(
    gltf: &Gltf,
    meshes: &Assets<GltfMesh>,
    nodes: &Assets<GltfNode>,
    server: &AssetServer,
) -> Option<Vec<Part>> {
    let mut parent = HashMap::new();
    for handle in &gltf.nodes {
        for child in &nodes.get(handle)?.children {
            parent.insert(child.id(), handle.clone());
        }
    }
    let world = |mut handle: Handle<GltfNode>| -> Option<Transform> {
        let mut transform = nodes.get(&handle)?.transform;
        while let Some(up) = parent.get(&handle.id()) {
            transform = nodes.get(up)?.transform * transform;
            handle = up.clone();
        }
        Some(transform)
    };
    let mut result = Vec::new();
    for handle in &gltf.nodes {
        let node = nodes.get(handle)?;
        let Some(mesh) = node.mesh.as_ref().and_then(|mesh| meshes.get(mesh)) else {
            continue;
        };
        let transform = world(handle.clone())?;
        for primitive in &mesh.primitives {
            let label = server.get_path(primitive.material.as_ref()?.id())?;
            let std_label = format!("{}/std", label.label()?);
            let standard: AssetPath<'static> = label.into_owned().with_label(std_label);
            result.push(Part {
                mesh: primitive.mesh.clone(),
                material: server.load(standard),
                transform,
                label: Label::from_extras(
                    primitive
                        .material_extras
                        .as_ref()
                        .map(|extras| extras.value.as_str()),
                ),
            });
        }
    }
    (!result.is_empty()).then_some(result)
}
