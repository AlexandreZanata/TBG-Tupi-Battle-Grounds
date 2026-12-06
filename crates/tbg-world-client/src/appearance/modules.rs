//! Hair and beard modules bound to the body's own joints (ART-016-I04): the module file's
//! primitives are skinned to the look's skeleton and ride its shape through their anchors.
//! ADR-0056 wear modules (ART-017) bind the same way and take their piece's dye; a worn piece
//! that hides hair drops the hair module.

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
use super::wear::{Attire, WearItem};
use super::wear_material::{WearMaterial, wear_material};
use crate::assets::{AssetCatalog, AssetId, AssetInstance};

/// On a look's root once its modules are spawned (or found absent).
#[derive(Component)]
pub struct ModulesDressed;

/// A spawned hair, beard or wear primitive; despawned with its body scene or when its look changes.
#[derive(Component)]
pub struct LookModule;

/// How a module is coloured: hair modules by the look's hair colour, wear by the piece's dye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Paint {
    Hair,
    Wear(u8),
}

/// A module file a look wears or waits for.
struct Load {
    id: String,
    lod: usize,
    paint: Paint,
    file: Handle<Gltf>,
}

/// Module files a look wears: kept while worn so an edited look re-dresses from files already in
/// memory instead of reloading them.
#[derive(Component)]
pub struct ModuleLoads {
    _files: Vec<Load>,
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
    wear: ResMut<'w, Assets<WearMaterial>>,
    bindposes: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
    cache: ResMut<'w, LookCache>,
}

/// Sidecar module ids a look wears: its hair style unless a worn piece hides it, its beard
/// unless it is "none", and every visible worn piece with its dye.
/// ADR-0056: small accessories (an amulet, a pouch) are not drawn on a far body (LOD 1 and
/// beyond), where they span a pixel or two but still cost a draw.
fn shown_at(item: &WearItem, lod: usize) -> bool {
    lod == 0 || !matches!(item.wear.slot.as_str(), "amulet" | "utility")
}

fn module_ids(
    look: &CharacterAppearance,
    attire: &Attire,
    (lod, sidecar): (usize, &Sidecar),
) -> Vec<(String, Paint)> {
    let catalog = catalog();
    let hair = catalog
        .hair_styles
        .get(usize::from(look.hair_style))
        .filter(|_| !attire.hides_hair(&|id| sidecar.modules.contains_key(id)))
        .map(|style| format!("hair.{}", style.id));
    let beard = (look.beard_style > 0)
        .then(|| catalog.beard_styles.get(usize::from(look.beard_style)))
        .flatten()
        .map(|style| format!("beard.{}", style.id));
    let wear = attire
        .drawn()
        .filter(|(item, _)| shown_at(item, lod))
        .filter_map(|(item, dye)| Some((item.module()?, Paint::Wear(dye))));
    hair.into_iter()
        .chain(beard)
        .map(|id| (id, Paint::Hair))
        .chain(wear)
        .collect()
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
        let loads = start_loads(look, instance.lod, sidecar, &assets, &server);
        let settled = |handle: &Handle<Gltf>| {
            server.is_loaded_with_dependencies(handle) || server.load_state(handle).is_failed()
        };
        if !loads.iter().all(|load| settled(&load.file)) {
            commands.entity(root).insert(ModuleLoads { _files: loads });
            continue;
        }
        worn.remove(&mut commands, look.scene);
        let key = look.look.encode();
        for load in &loads {
            let (Some(gltf), Some(module)) =
                (parts.gltfs.get(&load.file), sidecar.modules.get(&load.id))
            else {
                warn!(
                    "identity: module {} is unavailable; the look shows without it",
                    load.id
                );
                continue;
            };
            let module = Module {
                key: &key,
                lod: load.lod,
                anchors: &module.anchors[load.lod],
                paint: load.paint,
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
    look: &RiggedLook,
    lod: usize,
    sidecar: &Sidecar,
    assets: &AssetCatalog,
    server: &AssetServer,
) -> Vec<Load> {
    module_ids(&look.look, &look.attire, (lod, sidecar))
        .into_iter()
        .filter_map(|(id, paint)| {
            let module = sidecar.modules.get(&id)?;
            // A module without anchors at the body's LOD falls back to its full-detail file.
            let lod = Some(lod.min(LODS - 1))
                .filter(|lod| !module.anchors[*lod].is_empty())
                .unwrap_or(0);
            let entry = assets.entry(&AssetId::parse(&module.asset)?)?;
            let file = entry.lods.get(lod)?;
            Some(Load {
                id,
                lod,
                paint,
                file: server.load(file.path.clone()),
            })
        })
        .collect()
}

struct Module<'a> {
    key: &'a LookKey,
    lod: usize,
    anchors: &'a [u32],
    paint: Paint,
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
            let mut spawned = commands.spawn((
                LookModule,
                Mesh3d(baked),
                SkinnedMesh {
                    inverse_bindposes: inverse_bindposes.clone(),
                    joints: joints.clone(),
                },
                Transform::default(),
                Visibility::default(),
                ChildOf(look.scene),
            ));
            let source = primitive.material.as_ref();
            match module.paint {
                Paint::Hair => spawned.insert(MeshMaterial3d(out.hair(
                    look.look.hair_color,
                    source,
                    parts,
                ))),
                Paint::Wear(dye) => spawned.insert(MeshMaterial3d(out.dyed(dye, source, parts))),
            };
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
        if let Some(baked) = self.cache.meshes.get(&(*key, 0, base.id())) {
            return Some(baked.clone());
        }
        let baked = bake_module(self.meshes.get(base)?, displacement, anchors)?;
        let handle = self.meshes.add(baked);
        self.cache
            .meshes
            .insert((*key, 0, base.id()), handle.clone());
        Some(handle)
    }

    /// ADR-0056: the wear module's authored material with the piece's dye on its mask.
    fn dyed(
        &mut self,
        dye: u8,
        source: Option<&Handle<GltfMaterial>>,
        parts: &GltfParts,
    ) -> Handle<WearMaterial> {
        let key = (dye, source.map(Handle::id).unwrap_or_default());
        if let Some(material) = self.cache.wear.get(&key) {
            return material.clone();
        }
        let base = source
            .and_then(|source| parts.materials.get(source))
            .map(standard_material_from_gltf_material)
            .unwrap_or_default();
        let handle = self.wear.add(wear_material(base, dye));
        self.cache.wear.insert(key, handle.clone());
        handle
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
        // The authored alpha mask stays: fur layers pick their hairs by its cutoff, and alpha to
        // coverage would skip that cutoff and write partial alpha into the creator portrait's
        // transparent target, so the backdrop showed through hair and beards.
        material.base_color = catalog()
            .hair_colors
            .get(usize::from(hair_color))
            .map_or(Color::WHITE, |color| srgb(&color.srgb));
        let handle = self.materials.add(material);
        self.cache.hair.insert(key, handle.clone());
        handle
    }
}

#[cfg(test)]
mod tests {
    /// Fur layers pick fewer hairs per shell through vertex alpha against the mask cutoff
    /// (`hair`, C022-I02). The depth prepass every world camera runs, and the shadow pass, must
    /// test that same alpha: a hair the main pass discards but the prepass keeps leaves depth with
    /// nothing drawn, and the frame's clear colour shows through the hair in play.
    #[test]
    fn c022_the_prepass_tests_the_vertex_alpha_the_main_pass_tests() {
        let shader =
            include_str!("../../../../third_party/bevy_pbr/src/render/pbr_prepass_functions.wesl");
        let body = shader
            .split("fn prepass_sample_color_and_alpha_discard")
            .nth(1)
            .expect("the shared prepass alpha test");
        let tinted = body
            .find("output_color = output_color * in.color;")
            .expect("the vertex colour reaches the prepass alpha test");
        let tested = body
            .find("prepass_alpha_discard(flags, alpha_cutoff, output_color);")
            .expect("the prepass alpha test");
        assert!(tinted < tested, "the vertex colour applies before the test");
        let main = include_str!("../../../../third_party/bevy_pbr/src/render/pbr_fragment.wesl");
        assert!(
            main.contains("pbr_input.material.base_color = in.color;"),
            "the main pass still starts its base colour from the vertex colour"
        );
    }
}
