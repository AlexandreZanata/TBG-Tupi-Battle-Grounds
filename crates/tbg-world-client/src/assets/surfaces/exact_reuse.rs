//! Shares identical baked texture data across scoped native environment materials.

use std::sync::{Arc, Mutex, Weak};

use bevy::{
    asset::{LoadContext, StrongHandle},
    gltf::{GltfAssetLabel, GltfMaterial, gltf},
    image::ImageSampler,
    platform::collections::HashMap,
    prelude::*,
};

use super::{Pack, Role, Surface};

// All twelve matching City-kit image payloads total 12.25 MiB.
const CITY_COMPARISON_BYTES: usize = 16 * 1024 * 1024;
// Each verified tree has six textures with 24 MiB of mip data shared by its three LODs.
const TREE_COMPARISON_BYTES: usize = 24 * 1024 * 1024;
// Two 1024² chains and one 512² chain hold 12,582,908 comparison bytes.
const ARENA_COMPARISON_BYTES: usize = 12 * 1024 * 1024;

pub(super) struct SurfaceImages {
    assets: Weak<AssetServer>,
    city: ComparisonCache,
    foliage: FoliageCaches,
    arena: ComparisonCache,
}

struct ComparisonCache {
    max_bytes: usize,
    entries: Mutex<Vec<Entry>>,
}

struct FoliageCaches {
    cecropia: ComparisonCache,
    tree_a: ComparisonCache,
    tree_b: ComparisonCache,
}

impl Default for FoliageCaches {
    fn default() -> Self {
        Self {
            cecropia: ComparisonCache::new(TREE_COMPARISON_BYTES),
            tree_a: ComparisonCache::new(TREE_COMPARISON_BYTES),
            tree_b: ComparisonCache::new(TREE_COMPARISON_BYTES),
        }
    }
}

// The loader registry belongs to the AssetServer. The hook must not own the server
// that owns the hook. The app world instead keeps the server reference alive.
#[derive(Resource)]
struct AppAssetServer {
    _keep_alive: Arc<AssetServer>,
}

struct Entry {
    // Keep the exact comparison bytes separately because the canonical Image transfers its
    // staging bytes to the render world. The weak handle cannot keep a GPU image resident.
    metadata: Image,
    bytes: Box<[u8]>,
    handle: Weak<StrongHandle>,
}

impl SurfaceImages {
    pub(super) fn from_app(app: &mut App) -> Option<Arc<Self>> {
        let assets = Arc::new(app.world().get_resource::<AssetServer>()?.clone());
        app.insert_resource(AppAssetServer {
            _keep_alive: assets.clone(),
        });
        Some(Arc::new(Self {
            assets: Arc::downgrade(&assets),
            city: ComparisonCache::new(CITY_COMPARISON_BYTES),
            foliage: FoliageCaches::default(),
            arena: ComparisonCache::new(ARENA_COMPARISON_BYTES),
        }))
    }

    fn cache_for(&self, model: &str) -> Option<&ComparisonCache> {
        let (asset, file) = model.strip_prefix("environment/")?.split_once('/')?;
        if asset.starts_with("city_")
            || matches!(asset, "explorer_road_gate_east" | "explorer_road_gate_west")
        {
            return Some(&self.city);
        }
        if !matches!(file, "lod0.glb" | "lod1.glb" | "lod2.glb") {
            return None;
        }
        match asset {
            "forest_cecropia_a" => Some(&self.foliage.cecropia),
            "forest_tree_a" => Some(&self.foliage.tree_a),
            "forest_tree_b" => Some(&self.foliage.tree_b),
            _ => None,
        }
    }

    pub(super) fn share(
        &self,
        ctx: &mut LoadContext<'_>,
        gltf: &gltf::Gltf,
        model: &str,
        pack: &Pack,
    ) {
        let (cache, arena) = match self.cache_for(model) {
            Some(cache) => (cache, false),
            None if arena_pack(model, &pack.file) => (&self.arena, true),
            None => return,
        };
        if gltf.extensions_used().next().is_some() {
            return;
        }
        // This covers the five core material texture slots. Keep upstream handling
        // for inverted node materials, which the glTF loader constructs later.
        if gltf.nodes().any(|node| {
            let transform = Mat4::from_cols_array_2d(&node.transform().matrix());
            let determinant = transform.determinant();
            !determinant.is_finite() || determinant <= 0.0
        }) {
            return;
        }
        let Some(assets) = self.assets.upgrade() else {
            return;
        };
        let Some(materials) = surface_materials(ctx, gltf) else {
            return;
        };
        let mut canonical = HashMap::new();
        for texture in &pack.textures {
            if arena && !arena_surface(texture) {
                continue;
            }
            let label = GltfAssetLabel::Texture(texture.index);
            let Some(image) = ctx
                .get_labeled(label.to_string())
                .and_then(|asset| asset.get::<Image>())
            else {
                continue;
            };
            let Some(source) = assets.get_handle::<Image>(label.from_asset(ctx.path().clone()))
            else {
                continue;
            };
            if let Some(shared) = cache.intern(&assets, image) {
                canonical.insert(source.id(), shared);
            }
        }

        for (label, mut gltf_material, std_label, mut standard) in materials {
            if replace_slots(
                [
                    &mut gltf_material.base_color_texture,
                    &mut gltf_material.emissive_texture,
                    &mut gltf_material.metallic_roughness_texture,
                    &mut gltf_material.normal_map_texture,
                    &mut gltf_material.occlusion_texture,
                ],
                &canonical,
            ) {
                ctx.add_labeled_asset(label, gltf_material);
            }
            if replace_slots(
                [
                    &mut standard.base_color_texture,
                    &mut standard.emissive_texture,
                    &mut standard.metallic_roughness_texture,
                    &mut standard.normal_map_texture,
                    &mut standard.occlusion_texture,
                ],
                &canonical,
            ) {
                ctx.add_labeled_asset(std_label, standard);
            }
        }
    }
}

fn arena_pack(model: &str, pack: &str) -> bool {
    let Some((_, "lod0.glb")) = model
        .strip_prefix("environment/arena_")
        .and_then(|path| path.split_once('/'))
    else {
        return false;
    };
    // Verified Arena kit bakes carry the shared stone surfaces, with or without emissive.
    matches!(
        pack,
        "84dda9bf737ec258a5ab5fb3.png" | "af31cabc8986311178b9f813.png"
    )
}

fn arena_surface(texture: &Surface) -> bool {
    // The loader has verified each stamp against the embedded PNG. This only
    // limits cache admission. The decoded bytes, descriptor and sampler decide reuse.
    let (side, stamp) = match texture.role {
        Role::Normal => (1024, 3_965_763_224),
        Role::Albedo => (1024, 3_706_659_101),
        Role::Orm => (512, 2_474_940_555),
        _ => return false,
    };
    (texture.width, texture.height, texture.stamp) == (side, side, stamp)
}

impl ComparisonCache {
    fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes,
            entries: Mutex::default(),
        }
    }

    fn intern(&self, assets: &AssetServer, image: &Image) -> Option<Handle<Image>> {
        let bytes = image.data.as_deref()?;
        let mut sampler = image.sampler.clone();
        if let ImageSampler::Descriptor(descriptor) = &mut sampler {
            // The world profile owns this field and updates every live surface together.
            // Compare authored wrapping, filtering and LOD properties across profile changes.
            descriptor.anisotropy_clamp = 1;
        }
        let metadata = Image {
            data: None,
            data_order: image.data_order,
            texture_descriptor: image.texture_descriptor.clone(),
            sampler,
            texture_view_descriptor: image.texture_view_descriptor.clone(),
            asset_usage: image.asset_usage,
            copy_on_resize: image.copy_on_resize,
        };
        let mut entries = self.entries.lock().ok()?;
        entries.retain(|entry| entry.handle.strong_count() > 0);
        let mut current_bytes = 0;
        for entry in entries.iter() {
            current_bytes += entry.bytes.len();
            if entry.metadata == metadata
                && entry.bytes.as_ref() == bytes
                && let Some(handle) = entry.handle.upgrade()
            {
                return Some(Handle::Strong(handle));
            }
        }
        if current_bytes + bytes.len() > self.max_bytes {
            return None;
        }

        let handle = assets.add(image.clone());
        if let Handle::Strong(strong) = &handle {
            entries.push(Entry {
                metadata,
                bytes: bytes.into(),
                handle: Arc::downgrade(strong),
            });
        }
        Some(handle)
    }
}

fn surface_materials(
    ctx: &LoadContext<'_>,
    gltf: &gltf::Gltf,
) -> Option<Vec<(String, GltfMaterial, String, StandardMaterial)>> {
    gltf.materials()
        .map(|material| {
            let label = GltfAssetLabel::Material {
                index: material.index()?,
                is_scale_inverted: false,
            }
            .to_string();
            let std_label = format!("{label}/std");
            let gltf_material = ctx.get_labeled(&label)?.get::<GltfMaterial>()?.clone();
            let standard = ctx
                .get_labeled(&std_label)?
                .get::<StandardMaterial>()?
                .clone();
            Some((label, gltf_material, std_label, standard))
        })
        .collect()
}

fn replace_slots(
    slots: [&mut Option<Handle<Image>>; 5],
    canonical: &HashMap<AssetId<Image>, Handle<Image>>,
) -> bool {
    let mut changed = false;
    for slot in slots {
        if let Some(replacement) = slot.as_ref().and_then(|image| canonical.get(&image.id())) {
            *slot = Some(replacement.clone());
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        app::TaskPoolPlugin,
        asset::{AssetApp, AssetPlugin},
        image::ImageAddressMode,
    };

    #[test]
    fn shares_only_matching_surfaces_without_owning_their_lifetime() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>();
        let assets = app.world().resource::<AssetServer>();
        let reuse = ComparisonCache::new(CITY_COMPARISON_BYTES);
        let mut image = Image::default();
        image.texture_descriptor.format = Role::Albedo.format();
        image
            .sampler
            .get_or_init_descriptor()
            .set_anisotropic_filter(16);
        let original = reuse.intern(assets, &image).unwrap();
        let original_id = original.id();

        image
            .sampler
            .get_or_init_descriptor()
            .set_anisotropic_filter(2);
        let shared = reuse.intern(assets, &image).unwrap();
        assert_eq!(original_id, shared.id());
        assert_eq!(reuse.entries.lock().unwrap().len(), 1);

        // C022-I01: a change to decoded image data or authored sampling needs a new image.
        let mut different = image.clone();
        different.data.as_mut().unwrap()[0] ^= 1;
        assert_ne!(original_id, reuse.intern(assets, &different).unwrap().id());
        different = image.clone();
        different.texture_descriptor.format = Role::Normal.format();
        assert_ne!(original_id, reuse.intern(assets, &different).unwrap().id());
        different = image.clone();
        different.sampler.get_or_init_descriptor().address_mode_u = ImageAddressMode::Repeat;
        assert_ne!(original_id, reuse.intern(assets, &different).unwrap().id());

        drop(original);
        drop(shared);
        app.update();
        let assets = app.world().resource::<AssetServer>();
        assert_ne!(original_id, reuse.intern(assets, &image).unwrap().id());
        assert_eq!(reuse.entries.lock().unwrap().len(), 1);
    }

    #[test]
    fn foliage_routes_lods_to_independent_family_caches() {
        let reuse = SurfaceImages {
            assets: Weak::new(),
            city: ComparisonCache::new(CITY_COMPARISON_BYTES),
            foliage: FoliageCaches::default(),
            arena: ComparisonCache::new(ARENA_COMPARISON_BYTES),
        };
        let model = "environment/forest_cecropia_a/lod0.glb";

        let city = reuse.cache_for("environment/city_gate/lod0.glb").unwrap();
        let base = reuse.cache_for(model).unwrap();
        let alternate = reuse
            .cache_for("environment/forest_cecropia_a/lod2.glb")
            .unwrap();
        let other_family = reuse
            .cache_for("environment/forest_tree_a/lod0.glb")
            .unwrap();
        assert!(std::ptr::eq(base, alternate));
        assert!(!std::ptr::eq(base, city));
        assert!(!std::ptr::eq(base, other_family));
        assert_eq!(city.max_bytes, CITY_COMPARISON_BYTES);
        assert_eq!(base.max_bytes, TREE_COMPARISON_BYTES);
        assert!(
            reuse
                .cache_for("environment/forest_cecropia_a/preview.glb")
                .is_none()
        );
        assert!(
            reuse
                .cache_for("environment/forest_tree_fern_a/lod0.glb")
                .is_none()
        );
    }

    #[test]
    fn arena_comparison_budget_admits_only_the_verified_surface_chains() {
        // ART-011-I08: Admit only the registered Arena packs and verified image chains.
        let pack = "af31cabc8986311178b9f813.png";
        let model = "environment/arena_great_gate/lod0.glb";
        assert!(arena_pack(model, pack));
        assert!(arena_pack(model, "84dda9bf737ec258a5ab5fb3.png"));
        assert!(!arena_pack(model, "other.png"));
        assert!(!arena_pack("environment/arena_great_gate/lod1.glb", pack));
        assert!(!arena_pack("environment/city_gate/lod0.glb", pack));

        let mut comparison_bytes = 0;
        for (index, (role, width, stamp)) in [
            (Role::Normal, 1024, 3_965_763_224),
            (Role::Orm, 512, 2_474_940_555),
            (Role::Albedo, 1024, 3_706_659_101),
        ]
        .into_iter()
        .enumerate()
        {
            let mut surface = Surface {
                index,
                role,
                width,
                height: width,
                stamp,
            };
            assert!(arena_surface(&surface));
            comparison_bytes += width as usize * width as usize * 4 + surface.tail_bytes();
            surface.stamp ^= 1;
            assert!(!arena_surface(&surface));
            surface.stamp = stamp;
            surface.height /= 2;
            assert!(!arena_surface(&surface));
            surface.height = width;
            surface.role = Role::Emissive;
            assert!(!arena_surface(&surface));
        }
        assert_eq!(comparison_bytes, ARENA_COMPARISON_BYTES - 4);
    }
}
