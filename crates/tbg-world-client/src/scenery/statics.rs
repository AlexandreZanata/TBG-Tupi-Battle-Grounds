//! Static props as shared mesh instances (PERF02), for the prototype forest
//! and the online regions (ADR-0024).
//!
//! Each registry model is loaded once. Every placement becomes one entity per
//! mesh primitive holding the model's shared mesh and material handles, so the
//! renderer batches all copies and no scene hierarchy, animation player or
//! per-instance asset state exists for scenery. Models still resolve by
//! registry ID (C014); the registry path is the only file location used.

use std::collections::HashMap;

use bevy::{
    asset::AssetPath,
    camera::visibility::VisibilityRange,
    gltf::{Gltf, GltfMesh, GltfNode},
    light::NotShadowCaster,
    prelude::*,
};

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
}

#[derive(Resource, Default)]
pub(crate) struct StaticProps {
    pending: Vec<Placement>,
    models: HashMap<AssetId, Vec<Handle<Gltf>>>,
    parts: HashMap<AssetId, Vec<Vec<Part>>>,
    wind_materials: HashMap<(Handle<StandardMaterial>, bool), Handle<super::wind::Foliage>>,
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
    for placement in pending.iter() {
        if models.contains_key(&placement.id) {
            continue;
        }
        let Some(entry) = registry.get(&placement.id) else {
            warn!("Static prop {} is not in the asset registry", placement.id);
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
pub(crate) fn spawn(
    mut commands: Commands,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    meshes: Res<Assets<GltfMesh>>,
    nodes: Res<Assets<GltfNode>>,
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
        if let Some(groups) = groups {
            resolved.insert(id.clone(), groups);
        }
    }
    let StaticProps {
        pending,
        parts,
        parent,
        wind,
        wind_materials,
        ..
    } = &mut *props;
    pending.retain(|placement| {
        let Some(levels) = parts.get(&placement.id) else {
            return true;
        };
        let flex = match placement.id.as_str() {
            "forest_grass_a" | "forest_flower_a" | "forest_reed_a" | "forest_fern_a" => {
                Some(Vec4::new(0.046, 0.025, 0.025, 0.60))
            }
            "forest_tree_fern_a" | "forest_shrub_a" => Some(Vec4::new(0.049, 0.031, 0.48, 1.8)),
            "forest_cecropia_a" | "forest_parana_pine_a" | "forest_tree_a" | "forest_tree_b" => {
                Some(Vec4::new(0.092, 0.040, 3.0, 7.3))
            }
            _ => None,
        };
        let sways = *wind && flex.is_some() && foliage.is_some();
        // The woody branches can cross the near plane just as completely as leaf cards.
        // Mark every primitive of these botanical models, including their distant LOD.
        let camera_cover = matches!(
            placement.id.as_str(),
            "forest_tree_a"
                | "forest_tree_b"
                | "forest_tree_fern_a"
                | "forest_cecropia_a"
                | "forest_parana_pine_a"
                | "forest_shrub_a"
        );
        let fading = foliage.is_some() && camera_cover;
        if (sways || fading)
            && levels
                .iter()
                .flatten()
                .any(|part| !standards.contains(&part.material))
        {
            return true;
        }
        for (level, part) in levels
            .iter()
            .enumerate()
            .flat_map(|(level, group)| group.iter().map(move |part| (level, part)))
        {
            let mut entity = commands.spawn((
                Mesh3d(part.mesh.clone()),
                placement.transform * part.transform,
            ));
            if (sways || fading)
                && let Some(flex) = flex
                && let Some(store) = foliage.as_deref_mut()
                && let Some(base) = standards.get(&part.material)
            {
                let handle = wind_materials
                    .entry((part.material.clone(), *wind))
                    .or_insert_with(|| {
                        store.add(super::wind::Foliage {
                            base: base.clone(),
                            extension: super::wind::Breeze {
                                flex: if *wind {
                                    flex
                                } else {
                                    Vec4::new(0., 0., flex.z, flex.w)
                                },
                                camera_fade: Vec4::ZERO,
                            },
                        })
                    });
                entity.insert(MeshMaterial3d(handle.clone()));
                if camera_cover {
                    entity.insert(super::canopy::Crown::new(handle.clone()));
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
        false
    });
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
            });
        }
    }
    (!result.is_empty()).then_some(result)
}
