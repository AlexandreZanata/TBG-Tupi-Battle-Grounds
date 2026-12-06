//! Baked meshes and look materials shared by every entity with the same look, kept only while
//! some entity still holds them (ADR-0047 performance budget).

use std::collections::HashMap;
use std::sync::Arc;

use bevy::{gltf::GltfMaterial, prelude::*};
use tbg_world_core::APPEARANCE_BYTES;

use super::material::SkinMaterial;
use super::wear_material::WearMaterial;

/// The encoded recipe: one key for shape, colours and overlays alike.
pub type LookKey = [u8; APPEARANCE_BYTES];

/// Seconds between sweeps for entries no entity uses any more.
const SWEEP_SECONDS: f32 = 2.0;

/// A baked mesh: the look, the hidden-region mask it was cut for (0 for modules) and its base.
pub type MeshKey = (LookKey, u16, AssetId<Mesh>);

#[derive(Resource, Default)]
pub struct LookCache {
    pub meshes: HashMap<MeshKey, Handle<Mesh>>,
    pub skins: HashMap<(LookKey, AssetId<StandardMaterial>), Handle<SkinMaterial>>,
    /// Hair and beard materials by hair colour and module material.
    pub hair: HashMap<(u8, AssetId<GltfMaterial>), Handle<StandardMaterial>>,
    /// ADR-0056 wear materials by dye and module material.
    pub wear: HashMap<(u8, AssetId<GltfMaterial>), Handle<WearMaterial>>,
    since_sweep: f32,
}

impl LookCache {
    /// Entries in all maps, for the crowd measurements.
    pub fn len(&self) -> usize {
        self.meshes.len() + self.skins.len() + self.hair.len() + self.wear.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Some component besides the cache still holds the asset.
fn held<A: Asset>(handle: &Handle<A>) -> bool {
    match handle {
        Handle::Strong(strong) => Arc::strong_count(strong) > 1,
        Handle::Uuid(..) => true,
    }
}

pub(super) fn evict(time: Res<Time>, mut cache: ResMut<LookCache>) {
    cache.since_sweep += time.delta_secs();
    if cache.since_sweep < SWEEP_SECONDS {
        return;
    }
    cache.since_sweep = 0.0;
    cache.meshes.retain(|_, handle| held(handle));
    cache.skins.retain(|_, handle| held(handle));
    cache.hair.retain(|_, handle| held(handle));
    cache.wear.retain(|_, handle| held(handle));
}
