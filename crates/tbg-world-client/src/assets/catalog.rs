//! The loaded registry plus shared model and animation-graph handles (AF01).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, LoadState};
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::world_serialization::WorldAsset;

use super::instance::{AssetInstance, FallbackReason};
use super::registry::{AssetEntry, AssetId, Registry, RegistryError};

#[derive(Asset, TypePath)]
pub(super) struct RegistryAsset(Registry);

#[derive(Default, TypePath)]
pub(super) struct RegistryLoader;

#[derive(Debug)]
pub(super) enum RegistryLoadError {
    Io(std::io::Error),
    Invalid(RegistryError),
}

impl fmt::Display for RegistryLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "registry unreadable: {error}"),
            Self::Invalid(error) => write!(formatter, "registry rejected: {error}"),
        }
    }
}

impl std::error::Error for RegistryLoadError {}

impl AssetLoader for RegistryLoader {
    type Asset = RegistryAsset;
    type Settings = ();
    type Error = RegistryLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .await
            .map_err(RegistryLoadError::Io)?;
        Registry::parse(&bytes)
            .map(RegistryAsset)
            .map_err(RegistryLoadError::Invalid)
    }

    fn extensions(&self) -> &[&str] {
        &["json"]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogState {
    Loading,
    Ready,
    /// The registry is missing or was rejected as a whole (ART-011-I09).
    Failed,
}

type ModelKey = (AssetId, usize);

pub(super) enum Prepared {
    Pending,
    Scene(Handle<WorldAsset>),
    Unavailable(FallbackReason),
}

/// Shared graphics resources keyed by asset and LOD. Entities keep their own
/// transforms, poses and animation players.
#[derive(Resource)]
pub struct AssetCatalog {
    handle: Handle<RegistryAsset>,
    state: CatalogState,
    registry: Option<Registry>,
    models: HashMap<ModelKey, Handle<Gltf>>,
    graphs: HashMap<ModelKey, (Handle<AnimationGraph>, BTreeMap<String, AnimationNodeIndex>)>,
}

impl AssetCatalog {
    pub fn state(&self) -> &CatalogState {
        &self.state
    }

    pub fn registry(&self) -> Option<&Registry> {
        self.registry.as_ref()
    }

    pub fn entry(&self, id: &AssetId) -> Option<&AssetEntry> {
        self.registry.as_ref()?.get(id)
    }

    /// Models currently held in memory through shared handles.
    pub fn cached_models(&self) -> usize {
        self.models.len()
    }

    pub(super) fn graph(
        &self,
        id: &AssetId,
        lod: usize,
    ) -> Option<&(Handle<AnimationGraph>, BTreeMap<String, AnimationNodeIndex>)> {
        self.graphs.get(&(id.clone(), lod))
    }

    pub(super) fn prepare(
        &mut self,
        id: &AssetId,
        lod: usize,
        asset_server: &AssetServer,
        gltfs: &Assets<Gltf>,
        graphs: &mut Assets<AnimationGraph>,
    ) -> Prepared {
        let registry = match (&self.state, &self.registry) {
            (CatalogState::Loading, _) => return Prepared::Pending,
            (CatalogState::Ready, Some(registry)) => registry,
            _ => return Prepared::Unavailable(FallbackReason::RegistryUnavailable),
        };
        let Some(entry) = registry.get(id) else {
            return Prepared::Unavailable(FallbackReason::UnknownAsset);
        };
        let Some(file) = entry.lods.get(lod) else {
            return Prepared::Unavailable(FallbackReason::MissingLod);
        };
        let key = (id.clone(), lod);
        let handle = self
            .models
            .entry(key.clone())
            .or_insert_with(|| asset_server.load(file.path.clone()))
            .clone();
        if matches!(asset_server.load_state(&handle), LoadState::Failed(_)) {
            return Prepared::Unavailable(FallbackReason::LoadFailed);
        }
        if !asset_server.is_loaded_with_dependencies(&handle) {
            return Prepared::Pending;
        }
        let Some(gltf) = gltfs.get(&handle) else {
            return Prepared::Pending;
        };
        let Some(scene) = gltf
            .default_scene
            .clone()
            .or_else(|| gltf.scenes.first().cloned())
        else {
            return Prepared::Unavailable(FallbackReason::LoadFailed);
        };
        if !entry.animations.is_empty() && !self.graphs.contains_key(&key) {
            let mut states = Vec::new();
            let mut clips = Vec::new();
            for (state, clip) in &entry.animations {
                match gltf.named_animations.get(clip.as_str()) {
                    Some(handle) => {
                        states.push(state.clone());
                        clips.push(handle.clone());
                    }
                    None => warn!("asset {id}: clip {clip} for state {state} is not in the file"),
                }
            }
            let (graph, nodes) = AnimationGraph::from_clips(clips);
            self.graphs.insert(
                key,
                (graphs.add(graph), states.into_iter().zip(nodes).collect()),
            );
        }
        Prepared::Scene(scene)
    }
}

pub(super) fn start_loading(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(AssetCatalog {
        handle: asset_server.load(super::REGISTRY_PATH),
        state: CatalogState::Loading,
        registry: None,
        models: HashMap::new(),
        graphs: HashMap::new(),
    });
}

pub(super) fn track_registry(
    mut catalog: ResMut<AssetCatalog>,
    asset_server: Res<AssetServer>,
    registries: Res<Assets<RegistryAsset>>,
) {
    if catalog.state != CatalogState::Loading {
        return;
    }
    if let Some(asset) = registries.get(&catalog.handle) {
        info!(
            "asset registry revision {} with {} asset(s)",
            asset.0.revision,
            asset.0.len()
        );
        catalog.registry = Some(asset.0.clone());
        catalog.state = CatalogState::Ready;
    } else if matches!(
        asset_server.load_state(&catalog.handle),
        LoadState::Failed(_)
    ) {
        error!("asset registry could not be loaded; every asset shows the placeholder");
        catalog.state = CatalogState::Failed;
    }
}

/// Drops shared handles no instance uses, so Bevy can free the model (AF01 memory control).
pub(super) fn release_unused_models(
    mut catalog: ResMut<AssetCatalog>,
    mut removed: RemovedComponents<AssetInstance>,
    instances: Query<(Ref<AssetInstance>, Option<&super::instance::RequestedLod>)>,
) {
    // Removal or a LOD change can orphan a model; steady frames skip the scan.
    if removed.read().count() == 0 && !instances.iter().any(|(instance, _)| instance.is_changed()) {
        return;
    }
    let live: HashSet<ModelKey> = instances
        .iter()
        .flat_map(|(instance, pending)| {
            std::iter::once(instance.lod)
                .chain(pending.map(|r| r.0))
                .map(move |lod| (instance.id.clone(), lod))
        })
        .collect();
    catalog.models.retain(|key, _| live.contains(key));
    catalog.graphs.retain(|key, _| live.contains(key));
}
