//! Dresses a rigged body: its shape baked into shared mesh copies and its skin material
//! (ADR-0044 §2, §4). Runs once per bound scene; a changed recipe respawns the scene.

use bevy::{mesh::skinning::SkinnedMesh, prelude::*};

use super::bake::{Displacement, bake_body};
use super::bind::RiggedLook;
use super::cache::{LookCache, LookKey};
use super::family::IdentityFamily;
use super::material::{HumanSkin, SkinMaterial, skin_uniform};
use super::sidecar::{LODS, Sidecar};
use super::{AppearanceLook, BodyMetrics};
use crate::assets::{AssetInstance, InstanceState};

/// On a look's root once its body meshes and skin material are in place.
#[derive(Component)]
pub struct BodyDressed;

/// A recipe changed on a live body: drop the scene so binding reapplies the skeleton.
pub(super) fn redress_on_change(
    mut commands: Commands,
    mut changed: Query<
        (Entity, &AppearanceLook, &RiggedLook, &mut AssetInstance),
        Changed<AppearanceLook>,
    >,
) {
    for (entity, look, rigged, mut instance) in &mut changed {
        if rigged.look == look.0 {
            continue;
        }
        commands.entity(rigged.scene).despawn();
        commands.entity(entity).remove::<(
            RiggedLook,
            BodyDressed,
            BodyMetrics,
            super::modules::ModulesDressed,
        )>();
        instance.state = InstanceState::Loading;
    }
}

/// The resources a body swap reads and writes.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Wardrobe<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    standard: Res<'w, Assets<StandardMaterial>>,
    skins: ResMut<'w, Assets<SkinMaterial>>,
    cache: ResMut<'w, LookCache>,
}

pub(super) fn dress_bodies(
    mut commands: Commands,
    family: Option<Res<IdentityFamily>>,
    sidecars: Res<Assets<Sidecar>>,
    rigged: Query<(Entity, &RiggedLook), Without<BodyDressed>>,
    children: Query<&Children>,
    bodies: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>), With<SkinnedMesh>>,
    mut wardrobe: Wardrobe,
) {
    let Some(family) = family.filter(|family| family.ready(&sidecars)) else {
        return;
    };
    let Some(sidecar) = family.sidecar(&sidecars) else {
        return;
    };
    for (root, look) in &rigged {
        let key = look.look.encode();
        let mut displacements: [Option<Displacement>; LODS] = Default::default();
        for entity in children.iter_descendants(look.scene) {
            let Ok((mesh, material)) = bodies.get(entity) else {
                continue;
            };
            let Some(baked) = wardrobe.body_mesh(&key, &mesh.0, sidecar, look, &mut displacements)
            else {
                continue;
            };
            let skin = wardrobe.skin(&key, &material.0, look, &family, sidecar);
            commands
                .entity(entity)
                .insert((Mesh3d(baked), MeshMaterial3d(skin)))
                .remove::<MeshMaterial3d<StandardMaterial>>();
        }
        commands.entity(root).insert(BodyDressed);
    }
}

impl Wardrobe<'_> {
    /// The look's copy of a canonical body primitive; `None` for any other skinned primitive.
    fn body_mesh(
        &mut self,
        key: &LookKey,
        base: &Handle<Mesh>,
        sidecar: &Sidecar,
        look: &RiggedLook,
        displacements: &mut [Option<Displacement>; LODS],
    ) -> Option<Handle<Mesh>> {
        if let Some(baked) = self.cache.meshes.get(&(*key, base.id())) {
            return Some(baked.clone());
        }
        let mesh = self.meshes.get(base)?;
        let vertices = u32::try_from(mesh.count_vertices()).ok()?;
        let lod = sidecar
            .vertices
            .iter()
            .position(|count| *count == vertices)?;
        let displacement = displacements[lod]
            .get_or_insert_with(|| Displacement::new(sidecar, &look.shape.weights, lod));
        let baked = bake_body(mesh, displacement)?;
        let handle = self.meshes.add(baked);
        self.cache.meshes.insert((*key, base.id()), handle.clone());
        Some(handle)
    }

    fn skin(
        &mut self,
        key: &LookKey,
        base: &Handle<StandardMaterial>,
        look: &RiggedLook,
        family: &IdentityFamily,
        sidecar: &Sidecar,
    ) -> Handle<SkinMaterial> {
        if let Some(skin) = self.cache.skins.get(&(*key, base.id())) {
            return skin.clone();
        }
        let material = SkinMaterial {
            base: self.standard.get(base).cloned().unwrap_or_default(),
            extension: HumanSkin {
                data: skin_uniform(&look.look, sidecar),
                mask: Some(family.mask.clone()),
                layers: family.layer_array(),
            },
        };
        let handle = self.skins.add(material);
        self.cache.skins.insert((*key, base.id()), handle.clone());
        handle
    }
}
