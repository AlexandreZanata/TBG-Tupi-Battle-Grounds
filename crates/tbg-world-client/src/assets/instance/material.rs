//! Swap instance materials without touching the shared geometry or animation graph (ADR-0055).

use std::collections::{HashMap, HashSet};

use bevy::{
    asset::{AssetId as BevyAssetId, LoadState},
    gltf::{Gltf, GltfMaterial},
    prelude::*,
};

use crate::assets::{AssetCatalog, AssetId};

#[derive(Component, Clone, Debug, Eq, PartialEq)]
pub struct SurfaceStyle {
    pub tint_rgb: Option<[u8; 3]>,
    /// A published asset with matching material labels and authored UVs.
    pub donor: Option<AssetId>,
}

pub(super) struct SurfaceSlot {
    pub entity: Entity,
    pub base: Handle<StandardMaterial>,
    pub name: Option<String>,
}

#[derive(Component, Default)]
pub struct InstanceSurfaces {
    pub(super) base: Vec<SurfaceSlot>,
    shown: Option<SurfaceStyle>,
}

impl InstanceSurfaces {
    pub fn displays(&self, wanted: Option<&SurfaceStyle>) -> bool {
        self.shown.as_ref() == wanted
    }
}

/// The standard material a mesh shows whenever a temporary effect is not standing in for it.
///
/// An effect that swaps a mesh's `MeshMaterial3d<StandardMaterial>` for a variant of its own
/// parks the handle here (ADR-0061). Surface styles and body dressing read and write the parked
/// handle while it is there, so a style applied during the effect is the one the mesh returns to.
#[derive(Component, Clone, Debug)]
pub struct DisplacedSurface(pub Handle<StandardMaterial>);

type VariantKey = (
    BevyAssetId<StandardMaterial>,
    Option<[u8; 3]>,
    Option<BevyAssetId<Image>>,
);
type Variants = HashMap<VariantKey, BevyAssetId<StandardMaterial>>;

#[derive(Default)]
pub(in crate::assets) struct MaterialCache {
    variants: Variants,
    donors: HashMap<AssetId, Handle<Gltf>>,
    loading: HashSet<AssetId>,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::assets) fn apply(
    mut roots: Query<(Option<&SurfaceStyle>, &mut InstanceSurfaces)>,
    mut meshes: Query<(
        Option<&mut MeshMaterial3d<StandardMaterial>>,
        Option<&mut DisplacedSurface>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    catalog: Res<AssetCatalog>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    imported: Res<Assets<GltfMaterial>>,
    mut cache: Local<MaterialCache>,
    mut planned: Local<Vec<(Entity, Handle<StandardMaterial>)>>,
) {
    cache.loading.clear();
    for (style, mut surfaces) in &mut roots {
        if surfaces.displays(style) {
            continue;
        }
        let donor = style.and_then(|style| style.donor.as_ref());
        let donor = match load_donor(donor, &mut cache, &catalog, &server, &gltfs) {
            Donor::Pending => continue,
            Donor::Ready(donor) => donor,
        };
        planned.clear();
        for slot in &surfaces.base {
            let texture = donor.and_then(|model| find_albedo(model, slot, &imported));
            let tint = style.and_then(|style| style.tint_rgb);
            let Some(handle) = variant(
                &mut materials,
                &mut cache.variants,
                &slot.base,
                tint,
                texture,
            ) else {
                break;
            };
            planned.push((slot.entity, handle));
        }
        if planned.len() != surfaces.base.len() {
            continue;
        }
        for (entity, handle) in planned.drain(..) {
            match meshes.get_mut(entity) {
                Ok((_, Some(mut parked))) => parked.0 = handle,
                Ok((Some(mut shown), None)) => shown.0 = handle,
                _ => {}
            }
        }
        surfaces.shown = style.cloned();
    }
    // Keep donors only while decoding. Rendered materials own the texture handles they use.
    let MaterialCache {
        donors,
        loading,
        variants,
    } = &mut *cache;
    donors.retain(|id, _| loading.contains(id));
    if variants.len() > 512 {
        variants.retain(|_, id| materials.contains(*id));
    }
}

enum Donor<'a> {
    Pending,
    Ready(Option<&'a Gltf>),
}

fn load_donor<'a>(
    id: Option<&AssetId>,
    cache: &mut MaterialCache,
    catalog: &AssetCatalog,
    server: &AssetServer,
    gltfs: &'a Assets<Gltf>,
) -> Donor<'a> {
    let Some(id) = id else {
        return Donor::Ready(None);
    };
    let Some(file) = catalog.entry(id).and_then(|asset| asset.lods.first()) else {
        return Donor::Ready(None);
    };
    let handle = cache
        .donors
        .entry(id.clone())
        .or_insert_with(|| server.load(file.path.clone()));
    if matches!(server.load_state(&*handle), LoadState::Failed(_)) {
        return Donor::Ready(None);
    }
    if !server.is_loaded_with_dependencies(&*handle) {
        cache.loading.insert(id.clone());
        return Donor::Pending;
    }
    Donor::Ready(gltfs.get(&*handle))
}

fn find_albedo<'a>(
    model: &Gltf,
    slot: &SurfaceSlot,
    materials: &'a Assets<GltfMaterial>,
) -> Option<&'a Handle<Image>> {
    let source = model.named_materials.get(slot.name.as_deref()?)?;
    materials.get(source)?.base_color_texture.as_ref()
}

fn variant(
    materials: &mut Assets<StandardMaterial>,
    variants: &mut Variants,
    base: &Handle<StandardMaterial>,
    tint: Option<[u8; 3]>,
    texture: Option<&Handle<Image>>,
) -> Option<Handle<StandardMaterial>> {
    if tint.is_none() && texture.is_none() {
        return Some(base.clone());
    }
    let key = (base.id(), tint, texture.map(Handle::id));
    if let Some(handle) = variants
        .get(&key)
        .and_then(|id| materials.get_strong_handle(*id))
    {
        return Some(handle);
    }
    let mut material = materials.get(base)?.clone();
    if let Some([r, g, b]) = tint {
        let tint = Color::srgb_u8(r, g, b).to_linear();
        let base = material.base_color.to_linear();
        material.base_color = Color::LinearRgba(LinearRgba::new(
            base.red * tint.red,
            base.green * tint.green,
            base.blue * tint.blue,
            base.alpha,
        ));
    }
    if let Some(texture) = texture {
        material.base_color_texture = Some(texture.clone());
    }
    let handle = materials.add(material);
    variants.insert(key, handle.id());
    Some(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0055_material_variants_share_handles_and_leave_original_pbr_unchanged() {
        let mut materials = Assets::<StandardMaterial>::default();
        let mut images = Assets::<Image>::default();
        let original_texture = images.add(Image::default());
        let alternate_texture = images.add(Image::default());
        let base = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(original_texture.clone()),
            metallic: 0.3,
            ..default()
        });
        let mut variants = Variants::new();
        let tint = Some([164, 207, 123]);
        let first = variant(
            &mut materials,
            &mut variants,
            &base,
            tint,
            Some(&alternate_texture),
        )
        .unwrap();
        let same = variant(
            &mut materials,
            &mut variants,
            &base,
            tint,
            Some(&alternate_texture),
        )
        .unwrap();
        let other = variant(&mut materials, &mut variants, &base, tint, None).unwrap();
        let restored = variant(&mut materials, &mut variants, &base, None, None).unwrap();
        assert_eq!(first.id(), same.id());
        assert_ne!(first.id(), other.id());
        assert_eq!(restored.id(), base.id());
        let original = materials.get(&base).unwrap();
        let styled = materials.get(&first).unwrap();
        assert_eq!(original.base_color_texture, Some(original_texture));
        assert_eq!(styled.base_color_texture, Some(alternate_texture));
        assert_eq!(original.base_color, Color::WHITE);
        assert_ne!(styled.base_color, original.base_color);
        assert_eq!(styled.metallic, original.metallic);
    }
}
