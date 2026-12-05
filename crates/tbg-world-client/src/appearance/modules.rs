//! Hair and beard modules bound to the body's own joints (ART-016-I04): the module file's
//! primitives are skinned to the look's skeleton and ride its shape through their anchors.

use bevy::{
    ecs::system::SystemParam,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode, GltfSkin},
    mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    pbr::gltf::standard_material_from_gltf_material,
    prelude::*,
};
use tbg_world_core::CharacterAppearance;

use super::bake::{Displacement, bake_module};
use super::bind::RiggedLook;
use super::cache::{LookCache, LookKey};
use super::catalog::{catalog, srgb};
use super::dress::BodyDressed;
use super::family::IdentityFamily;
use super::sidecar::{LODS, Sidecar};
use crate::assets::{AssetCatalog, AssetId, AssetInstance};

/// On a look's root once its modules are spawned (or found absent).
#[derive(Component)]
pub struct ModulesDressed;

/// A spawned hair or beard primitive; despawned with its body scene or when its look changes.
#[derive(Component)]
pub struct LookModule;

/// The module files a look wears: sidecar module id, LOD and file. Kept while the look is worn,
/// so an edited look re-dresses from files already in memory instead of reloading them.
#[derive(Component)]
pub struct ModuleLoads {
    /// Only held: the handles keep the files loaded.
    _files: Vec<(String, usize, Handle<Gltf>)>,
}

#[derive(SystemParam)]
pub(super) struct GltfParts<'w> {
    gltfs: Res<'w, Assets<Gltf>>,
    nodes: Res<'w, Assets<GltfNode>>,
    skins: Res<'w, Assets<GltfSkin>>,
    meshes: Res<'w, Assets<GltfMesh>>,
    materials: Res<'w, Assets<GltfMaterial>>,
}

#[derive(SystemParam)]
pub(super) struct ModuleOutput<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    bindposes: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
    cache: ResMut<'w, LookCache>,
}

/// Sidecar module ids a recipe wears: its hair style, and its beard unless it is "none".
fn module_ids(look: &CharacterAppearance) -> impl Iterator<Item = String> {
    let catalog = catalog();
    let hair = catalog
        .hair_styles
        .get(usize::from(look.hair_style))
        .map(|style| format!("hair.{}", style.id));
    let beard = (look.beard_style > 0)
        .then(|| catalog.beard_styles.get(usize::from(look.beard_style)))
        .flatten()
        .map(|style| format!("beard.{}", style.id));
    hair.into_iter().chain(beard)
}

/// The scene's modules from an earlier look, replaced only once the new ones can spawn.
#[derive(SystemParam)]
pub(super) struct WornModules<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    modules: Query<'w, 's, (), With<LookModule>>,
}

impl WornModules<'_, '_> {
    fn remove(&self, commands: &mut Commands, scene: Entity) {
        for child in self.children.iter_descendants(scene) {
            if self.modules.contains(child) {
                commands.entity(child).despawn();
            }
        }
    }
}

pub(super) fn dress_modules(
    mut commands: Commands,
    server: Res<AssetServer>,
    assets: Res<AssetCatalog>,
    family: Option<Res<IdentityFamily>>,
    sidecars: Res<Assets<Sidecar>>,
    roots: Query<
        (Entity, &RiggedLook, &AssetInstance),
        (With<BodyDressed>, Without<ModulesDressed>),
    >,
    worn: WornModules,
    parts: GltfParts,
    mut out: ModuleOutput,
) {
    let Some(sidecar) = family
        .as_deref()
        .and_then(|family| family.sidecar(&sidecars))
    else {
        return;
    };
    for (root, look, instance) in &roots {
        // Loading a file the look already holds returns the same handle at once.
        let loads = start_loads(&look.look, instance.lod, sidecar, &assets, &server);
        let settled = |handle: &Handle<Gltf>| {
            server.is_loaded_with_dependencies(handle) || server.load_state(handle).is_failed()
        };
        if !loads.iter().all(|(_, _, handle)| settled(handle)) {
            commands.entity(root).insert(ModuleLoads { _files: loads });
            continue;
        }
        worn.remove(&mut commands, look.scene);
        let key = look.look.encode();
        for (id, lod, handle) in &loads {
            let (Some(gltf), Some(module)) = (parts.gltfs.get(handle), sidecar.modules.get(id))
            else {
                warn!("identity: module {id} is unavailable; the look shows without it");
                continue;
            };
            let module = Module {
                key: &key,
                lod: *lod,
                anchors: &module.anchors[*lod],
            };
            spawn_module(
                &mut commands,
                look,
                sidecar,
                gltf,
                &module,
                &parts,
                &mut out,
            );
        }
        commands
            .entity(root)
            .insert((ModuleLoads { _files: loads }, ModulesDressed));
    }
}

fn start_loads(
    look: &CharacterAppearance,
    lod: usize,
    sidecar: &Sidecar,
    assets: &AssetCatalog,
    server: &AssetServer,
) -> Vec<(String, usize, Handle<Gltf>)> {
    module_ids(look)
        .filter_map(|id| {
            let module = sidecar.modules.get(&id)?;
            // A module without anchors at the body's LOD falls back to its full-detail file.
            let lod = Some(lod.min(LODS - 1))
                .filter(|lod| !module.anchors[*lod].is_empty())
                .unwrap_or(0);
            let entry = assets.entry(&AssetId::parse(&module.asset)?)?;
            let file = entry.lods.get(lod)?;
            Some((id, lod, server.load(file.path.clone())))
        })
        .collect()
}

struct Module<'a> {
    key: &'a LookKey,
    lod: usize,
    anchors: &'a [u32],
}

fn spawn_module(
    commands: &mut Commands,
    look: &RiggedLook,
    sidecar: &Sidecar,
    gltf: &Gltf,
    module: &Module,
    parts: &GltfParts,
    out: &mut ModuleOutput,
) {
    let displacement = Displacement::new(sidecar, &look.shape.weights, module.lod);
    // Anchors run over the module's primitives in file order.
    let mut offset = 0;
    for node in gltf.nodes.iter().filter_map(|node| parts.nodes.get(node)) {
        let mesh = node.mesh.as_ref().and_then(|mesh| parts.meshes.get(mesh));
        let skin = node.skin.as_ref().and_then(|skin| parts.skins.get(skin));
        let (Some(mesh), Some(skin)) = (mesh, skin) else {
            continue;
        };
        let Some((joints, inverse_bindposes)) = bind_skin(skin, look, sidecar, &parts.nodes) else {
            warn!(
                "identity: module node {} uses joints the body lacks",
                node.name
            );
            continue;
        };
        let inverse_bindposes = out
            .bindposes
            .add(SkinnedMeshInverseBindposes::from(inverse_bindposes));
        for primitive in &mesh.primitives {
            let Some(count) = out.meshes.get(&primitive.mesh).map(Mesh::count_vertices) else {
                continue;
            };
            let Some(anchors) = module.anchors.get(offset..offset + count) else {
                warn!(
                    "identity: module anchors end before primitive {}",
                    primitive.name
                );
                return;
            };
            offset += count;
            let Some(baked) = out.module_mesh(module.key, &primitive.mesh, &displacement, anchors)
            else {
                continue;
            };
            let material = out.hair(look.look.hair_color, primitive.material.as_ref(), parts);
            commands.spawn((
                LookModule,
                Mesh3d(baked),
                MeshMaterial3d(material),
                SkinnedMesh {
                    inverse_bindposes: inverse_bindposes.clone(),
                    joints: joints.clone(),
                },
                Transform::default(),
                Visibility::default(),
                ChildOf(look.scene),
            ));
        }
    }
}

/// The module skin's joints mapped by name onto the look's skeleton, with the look's binds.
fn bind_skin(
    skin: &GltfSkin,
    look: &RiggedLook,
    sidecar: &Sidecar,
    nodes: &Assets<GltfNode>,
) -> Option<(Vec<Entity>, Vec<Mat4>)> {
    let pairs = skin
        .joints
        .iter()
        .map(|joint| {
            let name = &nodes.get(joint)?.name;
            let j = sidecar.joints.iter().position(|known| known == name)?;
            Some((*look.joints.get(j)?, *look.inverse_bindposes.get(j)?))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(pairs.into_iter().unzip())
}

impl ModuleOutput<'_> {
    fn module_mesh(
        &mut self,
        key: &LookKey,
        base: &Handle<Mesh>,
        displacement: &Displacement,
        anchors: &[u32],
    ) -> Option<Handle<Mesh>> {
        if let Some(baked) = self.cache.meshes.get(&(*key, base.id())) {
            return Some(baked.clone());
        }
        let baked = bake_module(self.meshes.get(base)?, displacement, anchors)?;
        let handle = self.meshes.add(baked);
        self.cache.meshes.insert((*key, base.id()), handle.clone());
        Some(handle)
    }

    /// The module's authored material, its near-white albedo tinted by the hair colour.
    fn hair(
        &mut self,
        hair_color: u8,
        source: Option<&Handle<GltfMaterial>>,
        parts: &GltfParts,
    ) -> Handle<StandardMaterial> {
        let key = (hair_color, source.map(Handle::id).unwrap_or_default());
        if let Some(material) = self.cache.hair.get(&key) {
            return material.clone();
        }
        let mut material = source
            .and_then(|source| parts.materials.get(source))
            .map(standard_material_from_gltf_material)
            .unwrap_or_default();
        // Strand tips and cards are alpha-tested: with MSAA (the creator portrait) coverage
        // smooths their edges instead of stepping them; without it Bevy falls back to the mask.
        if matches!(material.alpha_mode, AlphaMode::Mask(_)) {
            material.alpha_mode = AlphaMode::AlphaToCoverage;
        }
        material.base_color = catalog()
            .hair_colors
            .get(usize::from(hair_color))
            .map_or(Color::WHITE, |color| srgb(&color.srgb));
        let handle = self.materials.add(material);
        self.cache.hair.insert(key, handle.clone());
        handle
    }
}
