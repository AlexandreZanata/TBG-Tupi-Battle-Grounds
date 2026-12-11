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
//! frame, so light models load and draw a single level and knee-high cover owns no fade group.

use std::collections::{HashMap, HashSet};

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
use crate::assets::{AssetCatalog, AssetId, registry::LodFile};

/// Presentation policy for one prop: shadows and the distance it stays drawn.
#[derive(Clone, Copy)]
pub(crate) struct PropPresentation {
    pub(crate) shadows: bool,
    pub(crate) visible_until: Option<f32>,
}

#[derive(Clone)]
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

struct Model {
    authored_levels: usize,
    handles: Vec<Handle<Gltf>>,
    deferred: Vec<String>,
    shape: Option<Shape>,
    parts: Vec<Vec<Part>>,
}

/// A region switch or a live profile change must not fill a frame with mesh insertions.
const MAX_SPAWN_PER_FRAME: usize = 384;

impl Model {
    fn request(lods: &[LodFile], server: &AssetServer) -> Option<Self> {
        let estimate = lods.first()?.triangles;
        let (requested, deferred) = lods.split_at(initial_levels(estimate, lods.len()));
        Some(Self {
            authored_levels: lods.len(),
            handles: requested
                .iter()
                .map(|lod| server.load(lod.path.clone()))
                .collect(),
            deferred: deferred.iter().map(|lod| lod.path.clone()).collect(),
            shape: None,
            parts: Vec::new(),
        })
    }

    fn resolve(
        &mut self,
        server: &AssetServer,
        gltfs: &Assets<Gltf>,
        meshes: &Assets<GltfMesh>,
        nodes: &Assets<GltfNode>,
        mesh_data: &Assets<Mesh>,
    ) {
        let read = |handle: &Handle<Gltf>| parts(gltfs.get(handle)?, meshes, nodes, server);
        if self.shape.is_none() {
            let Some(lod0) = self.handles.first().and_then(read) else {
                return;
            };
            let Some(shape) = Shape::of(&lod0, mesh_data) else {
                return;
            };
            let selected = shape.levels_shown(self.authored_levels);
            self.handles.truncate(selected);
            let needed = selected - self.handles.len();
            self.handles.extend(
                self.deferred
                    .drain(..)
                    .take(needed)
                    .map(|path| server.load(path)),
            );
            self.parts.push(lod0);
            self.shape = Some(shape);
        }
        for handle in &self.handles[self.parts.len()..] {
            let Some(level) = read(handle) else { break };
            self.parts.push(level);
        }
    }

    fn ready(&self) -> Option<(Shape, &[Vec<Part>])> {
        if self.parts.len() == self.handles.len() {
            Some((self.shape?, &self.parts))
        } else {
            None
        }
    }

    /// True when the first level can never load. A failed deeper level only shortens the chain,
    /// so the model still settles with the levels that did load.
    fn unusable(&mut self, failed: impl Fn(&Handle<Gltf>) -> bool) -> bool {
        match self.handles.iter().position(failed) {
            Some(0) => true,
            Some(level) => {
                self.handles.truncate(level);
                self.deferred.clear();
                false
            }
            None => false,
        }
    }

    fn draw_range(&self, authored_range: Option<f32>) -> Option<f32> {
        authored_range.or((self.authored_levels > 1).then_some(LAST_LEVEL_END_M))
    }
}

#[derive(Resource, Default)]
pub(crate) struct StaticProps {
    pending: Vec<Placement>,
    request_models: bool,
    models: HashMap<AssetId, Model>,
    wind_materials: HashMap<
        (Handle<StandardMaterial>, Option<super::botany::Wind>),
        Handle<super::wind::Foliage>,
    >,
    pub(crate) wind: bool,
    /// Spawned parts become children of this entity, so a scene can be removed at once.
    parent: Option<Entity>,
    /// Translation from the shared scenery frame to the active region frame.
    scene_offset: Vec3,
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
            request_models: true,
            ..default()
        }
    }

    /// Forget every model whose first level failed to load and leave its placements out, so a
    /// broken file cannot keep the scene pending for ever. Returns the dropped model IDs.
    pub(crate) fn drop_failed(&mut self, failed: impl Fn(&Handle<Gltf>) -> bool) -> Vec<AssetId> {
        let mut lost = Vec::new();
        self.models.retain(|id, model| {
            let unusable = model.unusable(&failed);
            if unusable {
                lost.push(id.clone());
            }
            !unusable
        });
        if !lost.is_empty() {
            self.pending
                .retain(|placement| !lost.contains(&placement.id));
        }
        lost.sort();
        lost
    }

    #[cfg(test)]
    pub(crate) fn pending(&self) -> &[Placement] {
        &self.pending
    }

    #[cfg(test)]
    pub(crate) fn parent(&self) -> Option<Entity> {
        self.parent
    }

    /// Keep newly loaded analytical volumes in the same frame as existing props.
    pub(crate) fn set_scene_offset(&mut self, offset: Vec3) -> Vec3 {
        offset - std::mem::replace(&mut self.scene_offset, offset)
    }

    /// Retain the models and derived materials of a replacement world. A live quality change
    /// or a road crossing within that world keeps the complete authored set warm.
    pub(crate) fn keep_scene_models(&mut self, pristine: &[Placement]) {
        let needed: HashSet<_> = pristine.iter().map(|placement| &placement.id).collect();
        self.models.retain(|id, _| needed.contains(id));
        // A base handle can occur in several resolved primitives or LODs. Keep each
        // derived variant while any model in the new scene still uses that handle.
        let materials: HashSet<_> = self
            .models
            .values()
            .flat_map(|model| model.parts.iter().flatten().map(|part| &part.material))
            .collect();
        self.wind_materials
            .retain(|(material, _), _| materials.contains(material));
    }

    /// Replace the pending placements; loaded models stay shared.
    pub(crate) fn replace(&mut self, pending: Vec<Placement>, parent: Option<Entity>) {
        self.request_models = !pending.is_empty();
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
    if !props.request_models {
        return;
    }
    props.request_models = false;
    let StaticProps {
        pending, models, ..
    } = &mut *props;
    // A placement whose model is not registered can never spawn: drop it once, with one
    // warning per ID, so the region still settles and the log stays readable.
    let mut missing = std::collections::BTreeSet::new();
    pending.retain(|placement| {
        let known = registry
            .get(&placement.id)
            .is_some_and(|entry| !entry.lods.is_empty());
        if !known {
            missing.insert(placement.id.to_string());
        }
        known
    });
    for id in missing {
        warn!("Static prop {id} is not in the asset registry or has no model level");
    }
    for placement in pending.iter() {
        if models.contains_key(&placement.id) {
            continue;
        }
        let Some(entry) = registry.get(&placement.id) else {
            continue;
        };
        if let Some(model) = Model::request(&entry.lods, &server) {
            models.insert(placement.id.clone(), model);
        }
    }
}

/// Spawn ready placements within one frame's entity budget.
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
    let failed = |handle: &Handle<Gltf>| {
        matches!(server.load_state(handle), bevy::asset::LoadState::Failed(_))
    };
    for id in props.drop_failed(failed) {
        warn!("Static prop {id} failed to load; its placements are left out");
    }
    for model in props.models.values_mut() {
        if model.ready().is_none() {
            model.resolve(&server, &gltfs, &meshes, &nodes, &mesh_data);
        }
    }
    let StaticProps {
        pending,
        models,
        parent,
        wind,
        wind_materials,
        scene_offset,
        census,
        ..
    } = &mut *props;
    let (wind_on, has_foliage) = (*wind, foliage.is_some());
    let mut spawned = 0;
    pending.retain(|placement| {
        if spawned >= MAX_SPAWN_PER_FRAME {
            return true;
        }
        let Some(model) = models.get(&placement.id) else {
            return true;
        };
        let Some((shape, shown)) = model.ready() else {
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
        let mesh_count = shown.iter().map(Vec::len).sum::<usize>();
        let entities = mesh_count + usize::from(fading);
        // An authored model larger than the budget still makes progress on an empty frame.
        if spawned > 0 && spawned + entities > MAX_SPAWN_PER_FRAME {
            return true;
        }
        // Canopy keeps the leaf surface (light through leaves) whether or not it may fade.
        let extended = |part: &Part| has_foliage && (sway(part) || part.label.canopy);
        if shown
            .iter()
            .flatten()
            .any(|part| extended(part) && !standards.contains(&part.material))
        {
            return true;
        }
        // A chain cut to one level keeps the far end the full chain had.
        let visible_until = model.draw_range(placement.presentation.visible_until);
        let group = fading.then(|| commands.spawn_empty().id());
        spawned += entities;
        census[0] += 1;
        census[1] += mesh_count;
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
            let mut canopy = super::canopy::CanopyGroup::new(bounds, t, trunk, members);
            if *scene_offset != Vec3::ZERO {
                canopy.translate(*scene_offset);
            }
            let mut entity = commands.entity(group);
            entity.insert(canopy);
            if let Some(parent) = *parent {
                entity.insert(ChildOf(parent));
            }
        }
        false
    });
    if pending.is_empty() {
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

/// Optimistically prefetch dense or unmeasured chains. The actual LOD0 mesh remains authoritative.
fn initial_levels(estimate: u32, count: usize) -> usize {
    if matches!(estimate as usize, 1..=SINGLE_LEVEL_TRIANGLES) {
        count.min(1)
    } else {
        count
    }
}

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
        let Some(mesh) = node.mesh.as_ref() else {
            continue;
        };
        let mesh = meshes.get(mesh)?;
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

    fn handle(n: u8) -> Handle<Gltf> {
        let ids = [
            bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000001"),
            bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000002"),
            bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000003"),
            bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000004"),
            bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000005"),
        ];
        ids[usize::from(n)].clone()
    }

    #[test]
    fn replacing_a_scene_retains_shared_models_and_releases_departed_materials() {
        let arriving = AssetId::parse("arriving").unwrap();
        let departing = AssetId::parse("departing").unwrap();
        let departing_alias = AssetId::parse("departing_alias").unwrap();
        let shared = AssetId::parse("shared").unwrap();
        let keep = bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000001");
        let release = bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000002");
        let variant = bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000003");
        let placement = |id| Placement {
            id,
            transform: Transform::default(),
            presentation: PropPresentation {
                shadows: true,
                visible_until: None,
            },
        };
        let model = |id, material| Model {
            authored_levels: 2,
            handles: vec![handle(id), handle(4)],
            deferred: Vec::new(),
            shape: Some(Shape::default()),
            parts: vec![vec![Part {
                mesh: Handle::default(),
                material,
                transform: Transform::default(),
                label: Label::from_extras(None),
            }]],
        };
        let mut props = StaticProps::new(vec![placement(shared.clone())]);
        props.models.insert(shared.clone(), model(0, keep.clone()));
        props
            .models
            .insert(departing.clone(), model(1, release.clone()));
        props
            .models
            .insert(departing_alias.clone(), model(2, keep.clone()));
        props
            .wind_materials
            .insert((keep.clone(), None), variant.clone());
        props
            .wind_materials
            .insert((release.clone(), None), variant);

        props.keep_scene_models(&[placement(shared.clone()), placement(arriving.clone())]);

        assert!(!props.models.contains_key(&departing));
        assert!(!props.models.contains_key(&departing_alias));
        assert!(!props.models.contains_key(&arriving));
        assert_eq!(props.models[&shared].handles, vec![handle(0), handle(4)]);
        assert!(props.models[&shared].ready().is_none());
        assert_eq!(props.pending[0].id, shared);
        assert!(props.request_models);
        assert!(props.wind_materials.contains_key(&(keep, None)));
        assert!(!props.wind_materials.contains_key(&(release, None)));
        let shared = props.models.get_mut(&shared).unwrap();
        shared.parts.push(Vec::new());
        assert!(
            shared.ready().is_some(),
            "the retained in-flight level still resolves"
        );
    }

    #[test]
    fn a_model_that_fails_to_load_leaves_the_scene_settled_instead_of_pending_for_ever() {
        let placement = |id: &str| Placement {
            id: AssetId::parse(id).unwrap(),
            transform: Transform::default(),
            presentation: PropPresentation {
                shadows: false,
                visible_until: None,
            },
        };
        let model = |handles: Vec<Handle<Gltf>>| Model {
            authored_levels: handles.len(),
            handles,
            deferred: vec!["far_level.glb".to_owned()],
            shape: None,
            parts: Vec::new(),
        };
        let mut props = StaticProps::new(vec![placement("broken"), placement("broken")]);
        props.models.insert(
            AssetId::parse("broken").unwrap(),
            model(vec![handle(0), handle(1)]),
        );
        let failing = |h: &Handle<Gltf>| *h == handle(0) || *h == handle(3);
        assert!(!props.settled());
        assert_eq!(
            props.drop_failed(failing),
            vec![AssetId::parse("broken").unwrap()]
        );
        assert!(
            props.settled(),
            "a broken file must not keep the region pending"
        );
        assert!(props.models.is_empty());

        // A failed deeper level only shortens the chain; a healthy model is untouched.
        props.pending = vec![placement("shortened"), placement("fine")];
        props.models.insert(
            AssetId::parse("shortened").unwrap(),
            model(vec![handle(2), handle(3)]),
        );
        props
            .models
            .insert(AssetId::parse("fine").unwrap(), model(vec![handle(4)]));
        assert!(props.drop_failed(failing).is_empty());
        let shortened = &props.models[&AssetId::parse("shortened").unwrap()];
        assert_eq!(shortened.handles, vec![handle(2)]);
        assert!(
            shortened.deferred.is_empty(),
            "no deferred level after a failed one"
        );
        assert_eq!(props.pending.len(), 2);
    }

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

    #[test]
    fn c022_static_prefetch_preserves_authored_chains_and_checks_actual_geometry() {
        let registry =
            crate::assets::Registry::parse(include_bytes!("../../../../assets/registry.json"))
                .expect("the shipped registry parses");
        let asset = |key| {
            registry
                .get(&AssetId::parse(key).expect("static asset ID"))
                .expect("static asset in the registry")
        };
        let fern = asset("forest_fern_a");
        let tree = asset("forest_tree_a");
        assert!(fern.lods.len() > 1 && tree.lods.len() > 1);
        assert_eq!(initial_levels(fern.lods[0].triangles, fern.lods.len()), 1);
        assert_eq!(
            initial_levels(tree.lods[0].triangles, tree.lods.len()),
            tree.lods.len()
        );
        assert_eq!(initial_levels(0, tree.lods.len()), tree.lods.len());

        // A stale low estimate merely defers requests for a dense mesh. The shape chooses its chain.
        let dense = Shape {
            triangles: SINGLE_LEVEL_TRIANGLES + 1,
            ..default()
        };
        assert_eq!(dense.levels_shown(tree.lods.len()), tree.lods.len());
        let model = Model {
            authored_levels: fern.lods.len(),
            handles: vec![Handle::default()],
            deferred: Vec::new(),
            shape: Some(Shape {
                triangles: 952,
                ..default()
            }),
            parts: vec![Vec::new()],
        };
        assert_eq!(model.ready().map(|(_, parts)| parts.len()), Some(1));
        assert_eq!(model.draw_range(None), Some(LAST_LEVEL_END_M));
        assert_eq!(model.draw_range(Some(42.0)), Some(42.0));
        let single = Model {
            authored_levels: 1,
            ..model
        };
        assert_eq!(single.draw_range(None), None);
    }
}
