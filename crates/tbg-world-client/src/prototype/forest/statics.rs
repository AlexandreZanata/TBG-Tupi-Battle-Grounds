//! Static forest props as shared mesh instances (PERF02).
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

use super::PropPresentation;

pub(super) struct Placement {
    pub(super) id: AssetId,
    pub(super) transform: Transform,
    pub(super) presentation: PropPresentation,
}

#[derive(Clone)]
struct Part {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    transform: Transform,
}

#[derive(Resource, Default)]
pub(in crate::prototype) struct StaticProps {
    pending: Vec<Placement>,
    models: HashMap<AssetId, Handle<Gltf>>,
    parts: HashMap<AssetId, Vec<Part>>,
}

impl StaticProps {
    /// True once every placement is on screen.
    pub(in crate::prototype) fn settled(&self) -> bool {
        self.pending.is_empty()
    }

    pub(super) fn new(pending: Vec<Placement>) -> Self {
        Self {
            pending,
            ..default()
        }
    }
}

/// Start loading each distinct model once the registry is known.
pub(in crate::prototype) fn load(
    catalog: Res<AssetCatalog>,
    server: Res<AssetServer>,
    mut props: ResMut<StaticProps>,
) {
    let Some(registry) = catalog.registry() else {
        return;
    };
    if props.pending.is_empty() || !props.models.is_empty() {
        return;
    }
    let ids: Vec<AssetId> = props
        .pending
        .iter()
        .map(|placement| placement.id.clone())
        .collect();
    for id in ids {
        if props.models.contains_key(&id) {
            continue;
        }
        match registry.get(&id).and_then(|entry| entry.lods.first()) {
            Some(lod) => {
                props.models.insert(id, server.load(lod.path.clone()));
            }
            None => warn!("Static prop {id} is not in the asset registry"),
        }
    }
}

/// Spawn every placement whose model has finished loading.
pub(in crate::prototype) fn spawn(
    mut commands: Commands,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    meshes: Res<Assets<GltfMesh>>,
    nodes: Res<Assets<GltfNode>>,
    mut props: ResMut<StaticProps>,
) {
    if props.pending.is_empty() {
        return;
    }
    let models: Vec<(AssetId, Handle<Gltf>)> = props
        .models
        .iter()
        .filter(|(id, _)| !props.parts.contains_key(*id))
        .map(|(id, handle)| (id.clone(), handle.clone()))
        .collect();
    for (id, handle) in models {
        if let Some(gltf) = gltfs.get(&handle)
            && let Some(parts) = parts(gltf, &meshes, &nodes, &server)
        {
            props.parts.insert(id, parts);
        }
    }
    let StaticProps { pending, parts, .. } = &mut *props;
    pending.retain(|placement| {
        let Some(model) = parts.get(&placement.id) else {
            return true;
        };
        for part in model {
            let mut entity = commands.spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
                placement.transform * part.transform,
            ));
            if !placement.presentation.shadows {
                entity.insert(NotShadowCaster);
            }
            if let Some(end) = placement.presentation.visible_until {
                entity.insert(VisibilityRange {
                    start_margin: 0.0..0.0,
                    end_margin: (end - 6.0)..end,
                    use_aabb: false,
                });
            }
        }
        false
    });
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
