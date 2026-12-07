//! Assign one authored paint atlas per wild lifetime while sharing the rig and other PBR maps.
//! Titans and the ADR-0042 Prehistoric Wildlife share the manifest and the generation cycle.

use std::{collections::BTreeMap, sync::LazyLock};

use bevy::{asset::LoadState, gltf::GltfMaterialName, prelude::*};
use serde::Deserialize;

use super::{avatar::AvatarTarget, scene::Pooled};
use crate::assets::{AnimationBinding, AssetInstance, InstanceState};

type Families = BTreeMap<String, BTreeMap<String, Vec<String>>>;
#[derive(Deserialize)]
struct Manifest {
    variants: Families,
}

static FAMILIES: LazyLock<Families> = LazyLock::new(|| {
    serde_json::from_str::<Manifest>(include_str!(
        "../../../../assets/creatures/titan_skins.json"
    ))
    .map(|m| m.variants)
    .unwrap_or_default()
});

/// The initial resident uses the embedded forest palette. Respawn generations
/// select the next paint deterministically for every observer and every LOD.
fn atlas(asset: &str, generation: u64, lod: usize) -> Option<&'static str> {
    let variants = FAMILIES.get(asset)?;
    let count = variants.values().filter(|paths| !paths.is_empty()).count() + 1;
    let slot = (generation.saturating_sub(1) % count as u64) as usize;
    variants
        .values()
        .filter(|paths| !paths.is_empty())
        .nth(slot.checked_sub(1)?)?
        .get(lod)
        .map(String::as_str)
}

#[derive(Component)]
pub(super) struct BoundSkin {
    key: (u64, u64),
    player: Entity,
    lod: usize,
}
#[derive(Component)]
pub(super) struct Original(Handle<StandardMaterial>);
#[derive(Component)]
pub(super) struct Pending {
    root: Entity,
    key: (u64, u64),
    player: Entity,
    image: Handle<Image>,
}

pub(super) fn bind(
    mut commands: Commands,
    server: Res<AssetServer>,
    children: Query<&Children>,
    roots: Query<
        (
            Entity,
            &AvatarTarget,
            &AssetInstance,
            &AnimationBinding,
            Option<&BoundSkin>,
        ),
        Without<Pooled>,
    >,
    surfaces: Query<(
        &GltfMaterialName,
        &MeshMaterial3d<StandardMaterial>,
        Option<&Original>,
    )>,
) {
    for (root, target, instance, binding, old) in &roots {
        if instance.state != InstanceState::Ready
            || !FAMILIES.contains_key(instance.id.as_str())
            || old.is_some_and(|s| {
                s.key == target.key && s.lod == instance.lod && s.player == binding.player()
            })
        {
            continue;
        }
        let replacement = atlas(instance.id.as_str(), target.key.1, instance.lod);
        for primitive in children.iter_descendants(root) {
            let Ok((name, shown, original)) = surfaces.get(primitive) else {
                continue;
            };
            // Factory body materials are named for the atlas. Separate eyes and teeth keep their own materials.
            if !name.0.contains("_LOD_") {
                continue;
            }
            let base = original.map_or_else(|| shown.0.clone(), |o| o.0.clone());
            let mut mesh = commands.entity(primitive);
            mesh.insert((Original(base.clone()), MeshMaterial3d(base)))
                .remove::<Pending>();
            if let Some(path) = replacement {
                mesh.insert(Pending {
                    root,
                    key: target.key,
                    player: binding.player(),
                    image: server.load(path),
                });
            }
        }
        commands.entity(root).insert(BoundSkin {
            key: target.key,
            player: binding.player(),
            lod: instance.lod,
        });
    }
}

pub(super) fn apply(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: Local<
        std::collections::HashMap<
            (AssetId<StandardMaterial>, AssetId<Image>),
            Handle<StandardMaterial>,
        >,
    >,
    roots: Query<(&AvatarTarget, &AnimationBinding), Without<Pooled>>,
    pending: Query<(Entity, &Pending, &Original)>,
) {
    for (mesh, request, original) in &pending {
        let valid = roots
            .get(request.root)
            .is_ok_and(|(t, b)| t.key == request.key && b.player() == request.player);
        if !valid || matches!(server.load_state(&request.image), LoadState::Failed(_)) {
            commands.entity(mesh).remove::<Pending>();
            continue;
        }
        let Some(mip_count) = images
            .get(&request.image)
            .map(|img| img.texture_descriptor.mip_level_count)
        else {
            continue;
        };
        if mip_count == 1 {
            let Some(mut texture) = images.get_mut(&request.image) else {
                continue;
            };
            if !super::terrain::paint_mips(&mut texture) {
                commands.entity(mesh).remove::<Pending>();
                continue;
            }
        }
        let key = (original.0.id(), request.image.id());
        let handle = if let Some(existing) = cache.get(&key) {
            existing.clone()
        } else {
            let Some(mut material) = materials.get(&original.0).cloned() else {
                continue;
            };
            material.base_color_texture = Some(request.image.clone());
            let created = materials.add(material);
            cache.insert(key, created.clone());
            created
        };
        commands
            .entity(mesh)
            .insert(MeshMaterial3d(handle))
            .remove::<Pending>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_family_keeps_its_lifetime_palette_at_every_lod() {
        // Titans ship four mesh levels, ADR-0042 wildlife three; each lists one atlas per level.
        for (family, variants) in FAMILIES.iter() {
            assert_eq!(variants.len(), 3);
            let lods = variants.values().map(Vec::len).max().unwrap();
            assert!(
                variants
                    .values()
                    .all(|paths| paths.is_empty() || paths.len() == lods)
            );
            assert!(lods >= 3);
            for lod in 0..lods {
                assert_eq!(atlas(family, 1, lod), None);
                assert_eq!(atlas(family, 4, lod), None);
                for generation in [2, 3] {
                    let path = atlas(family, generation, lod).unwrap();
                    assert!(path.starts_with(&format!("creatures/{family}/skins/")));
                    assert!(path.ends_with(&format!("_lod{lod}.png")));
                }
                assert_ne!(atlas(family, 2, lod), atlas(family, 3, lod));
            }
        }
    }
}
