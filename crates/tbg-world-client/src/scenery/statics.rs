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
//! primitives may clear the chase camera; one [`super::canopy::CanopyGroup`] per plant tall
//! enough to block the camera ties the canopy of every LOD level to a single fade state.
//!
//! Every mesh entity is culled, extracted and queued for each view and render phase every
//! frame, so light models draw a single level (fewer entities and no crossfade pairs) and
//! knee-high cover owns no fade group.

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
    mesh::MeshTag,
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
    /// Placements, mesh entities and fade groups spawned since the last replacement.
    census: [usize; 3],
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
        self.census = [0; 3];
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
        census,
        ..
    } = &mut *props;
    let (wind_on, has_foliage) = (*wind, foliage.is_some());
    let settling = !pending.is_empty();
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
        let fading = has_foliage
            && shape
                .canopy
                .is_some_and(|bounds| super::canopy::may_block(bounds, &placement.transform));
        // Canopy keeps the leaf surface (light through leaves) whether or not it may fade.
        let extended = |part: &Part| has_foliage && (sway(part) || part.label.canopy);
        let shown = &levels[..shape.levels_shown(levels.len())];
        if shown
            .iter()
            .flatten()
            .any(|part| extended(part) && !standards.contains(&part.material))
        {
            return true;
        }
        // A chain cut to one level keeps the far end the full chain had.
        let visible_until = placement
            .presentation
            .visible_until
            .or((levels.len() > 1).then_some(LAST_LEVEL_END_M));
        let group = fading.then(|| commands.spawn_empty().id());
        census[0] += 1;
        census[1] += shown.iter().map(Vec::len).sum::<usize>();
        census[2] += usize::from(fading);
        let mut members = Vec::new();
        for (level, part) in shown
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
                entity.insert(MeshMaterial3d(handle));
                if part.label.canopy && group.is_some() {
                    // The fade rewrites this tag, never the material (see canopy::fade_tag).
                    entity.insert(MeshTag::new(0));
                    members.push(entity.id());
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
            if let Some(range) = lod_range(level, shown.len(), visible_until) {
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
    if settling && pending.is_empty() {
        let [placements, meshes, groups] = *census;
        debug!(placements, meshes, groups, "static scenery settled");
    }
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
        extension: super::wind::Breeze::new(flex, motion),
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

/// Models up to this many LOD0 triangles (grass, flowers, ferns, reeds, lily pads) draw LOD0
/// only. Each LOD level is one more entity that every view and render phase pays for on
/// the CPU every frame; for a model this light that costs more than its triangles save.
const SINGLE_LEVEL_TRIANGLES: usize = 1000;

/// Far end of the last LOD level of a chain without its own draw range.
const LAST_LEVEL_END_M: f32 = 134.0;

/// Model-level facts read once from the labels of LOD0.
#[derive(Clone, Copy, Default)]
struct Shape {
    /// Model-space box around every canopy primitive, if the model has fadeable canopy.
    canopy: Option<(Vec3, Vec3)>,
    /// Main trunk radius and height at scale 1, from the woody material.
    trunk: Option<(f32, f32)>,
    /// Triangles of every LOD0 primitive together.
    triangles: usize,
}

impl Shape {
    /// How many of a model's `count` LOD levels to spawn.
    fn levels_shown(&self, count: usize) -> usize {
        if self.triangles <= SINGLE_LEVEL_TRIANGLES {
            count.min(1)
        } else {
            count
        }
    }

    /// `None` until every mesh of LOD0 has loaded.
    fn of(lod0: &[Part], meshes: &Assets<Mesh>) -> Option<Self> {
        let mut triangles = 0;
        for part in lod0 {
            let mesh = meshes.get(&part.mesh)?;
            triangles += mesh
                .indices()
                .map_or(mesh.count_vertices(), |indices| indices.len())
                / 3;
        }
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
        Some(Self {
            canopy,
            trunk,
            triangles,
        })
    }
}

/// Adjacent mesh levels crossfade in the same interval. The first tier retains
/// the original 28–35 m transition, with a second transition for city buildings.
fn lod_range(level: usize, count: usize, visible_until: Option<f32>) -> Option<VisibilityRange> {
    if count == 1 && visible_until.is_none() {
        return None;
    }
    let cutoff = visible_until.unwrap_or(LAST_LEVEL_END_M);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_models_draw_one_level_out_to_the_range_their_chain_had() {
        let shape = |triangles| Shape {
            triangles,
            ..default()
        };
        // Published grass LOD0 has 308 triangles, a fern 952, a tree over 8000.
        assert_eq!(shape(308).levels_shown(2), 1);
        assert_eq!(shape(952).levels_shown(3), 1);
        assert_eq!(shape(8478).levels_shown(3), 3);
        // The single level ends where the cover's range (or a chain's last level) ended.
        let range = lod_range(0, 1, Some(42.0)).unwrap();
        assert_eq!(
            (range.start_margin, range.end_margin),
            (0.0..0.0, 36.0..42.0)
        );
        let chain_end = lod_range(2, 3, None).unwrap().end_margin;
        assert_eq!(
            lod_range(0, 1, Some(LAST_LEVEL_END_M)).unwrap().end_margin,
            chain_end
        );
    }
}
