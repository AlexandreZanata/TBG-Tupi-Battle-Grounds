//! Applies a look's skeleton to its freshly spawned body scene (ADR-0047 §3), inside scene binding
//! and before any bone length is measured, so aim, IK and grips see the look's limbs.

use std::collections::HashMap;

use bevy::{
    ecs::system::SystemParam,
    mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    prelude::*,
};
use tbg_world_core::CharacterAppearance;

use super::catalog::catalog;
use super::dress::BodyDressed;
use super::family::IdentityFamily;
use super::modules::{ModuleLoads, ModulesDressed};
use super::pelvis::PelvisScale;
use super::rig::RigPose;
use super::shape::Shape;
use super::sidecar::Sidecar;
use super::wear::Attire;
use super::{AppearanceLook, BodyMetrics};

/// A look's skeleton as bound to one scene: what dressing and module binding need.
#[derive(Component, Clone, Debug)]
pub struct RiggedLook {
    pub scene: Entity,
    pub look: CharacterAppearance,
    /// ADR-0048: the worn pieces the scene is dressed with.
    pub attire: Attire,
    pub shape: Shape,
    /// Joint entities in sidecar order.
    pub joints: Vec<Entity>,
    /// The look's inverse binds in sidecar order.
    pub inverse_bindposes: Vec<Mat4>,
}

/// The body scene's skin, resolved against the sidecar's joint order.
struct Skeleton {
    joints: Vec<Entity>,
    /// Sidecar joint index to skin joint index.
    skin_index: Vec<usize>,
    parents: Vec<Option<usize>>,
    canonical_handle: Handle<SkinnedMeshInverseBindposes>,
    /// Canonical inverse binds in sidecar order.
    canonical: Vec<Mat4>,
    /// Canonical inverse binds in skin order.
    skin_ib: Vec<Mat4>,
}

/// Where the scene's named nodes are; built once by scene binding.
pub struct SceneNodes<'a> {
    pub scene: Entity,
    pub descendants: &'a [Entity],
    pub by_name: &'a HashMap<&'a str, Entity>,
    /// ART-007 socket nodes: their offsets follow the body's scale.
    pub sockets: &'a [Entity],
}

#[derive(SystemParam)]
pub struct LookRig<'w, 's> {
    looks: Query<'w, 's, &'static AppearanceLook>,
    attires: Query<'w, 's, &'static Attire>,
    family: Option<Res<'w, IdentityFamily>>,
    sidecars: Res<'w, Assets<Sidecar>>,
    skins: Query<'w, 's, &'static mut SkinnedMesh>,
    bindposes: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
}

impl LookRig<'_, '_> {
    /// Rewrites the rest skeleton when `root` wears a look. Without the family the canonical body
    /// stays as published, which is the neutral look, never a torn one.
    pub fn apply(
        &mut self,
        commands: &mut Commands,
        root: Entity,
        nodes: &SceneNodes,
        parents: &Query<&ChildOf>,
        transforms: &mut Query<&mut Transform>,
    ) {
        let Ok(look) = self.looks.get(root).map(|look| look.0) else {
            return;
        };
        let Some(sidecar) = self
            .family
            .as_deref()
            .and_then(|f| f.sidecar(&self.sidecars))
        else {
            // ponytail: the sidecar is a few hundred KiB loaded at startup, normally long before a
            // body GLB; a body bound earlier keeps the neutral skeleton until it is respawned.
            warn!("identity: sidecar not loaded when {root} was bound; neutral skeleton kept");
            return;
        };
        let Some(skeleton) = self.skeleton(sidecar, nodes, parents) else {
            warn!("identity: {root}'s skin does not match the identity sidecar");
            return;
        };
        let shape = Shape::new(&look, catalog(), sidecar);
        let Some(rig) = RigPose::compute(sidecar, &skeleton.canonical, &skeleton.parents, &shape)
        else {
            return;
        };
        for (j, entity) in skeleton.joints.iter().enumerate() {
            if let Ok(mut transform) = transforms.get_mut(*entity) {
                transform.translation =
                    rig.local_translation(j, skeleton.parents[j], transform.translation);
            }
        }
        for socket in nodes.sockets {
            if let Ok(mut transform) = transforms.get_mut(*socket) {
                transform.translation *= rig.scale;
            }
        }
        let mut skin_order = skeleton.skin_ib.clone();
        for (j, &i) in skeleton.skin_index.iter().enumerate() {
            skin_order[i] = rig.inverse_bindposes[j];
        }
        let handle = self
            .bindposes
            .add(SkinnedMeshInverseBindposes::from(skin_order));
        for entity in nodes.descendants {
            if let Ok(mut skin) = self.skins.get_mut(*entity)
                && skin.inverse_bindposes == skeleton.canonical_handle
            {
                skin.inverse_bindposes = handle.clone();
            }
        }
        insert_pelvis(commands, &skeleton, sidecar, &rig, transforms);
        // A new scene (first spawn or a LOD switch) is dressed afresh.
        commands
            .entity(root)
            .remove::<(BodyDressed, ModulesDressed, ModuleLoads)>()
            .insert((
                BodyMetrics {
                    scale: rig.scale,
                    leg_ratio: shape.leg_ratio,
                    pelvis_factor: rig.pelvis_factor,
                    height_m: shape.height_m,
                    // Measured on the baked body by `dress`.
                    girth: 1.0,
                },
                RiggedLook {
                    scene: nodes.scene,
                    look,
                    attire: self.attires.get(root).copied().unwrap_or_default(),
                    shape,
                    joints: skeleton.joints,
                    inverse_bindposes: rig.inverse_bindposes,
                },
            ));
    }

    fn skeleton(
        &self,
        sidecar: &Sidecar,
        nodes: &SceneNodes,
        parents: &Query<&ChildOf>,
    ) -> Option<Skeleton> {
        let skin = nodes
            .descendants
            .iter()
            .find_map(|e| self.skins.get(*e).ok())?;
        let canonical_all = self.bindposes.get(&skin.inverse_bindposes)?;
        let joints = sidecar
            .joints
            .iter()
            .map(|name| nodes.by_name.get(name.as_str()).copied())
            .collect::<Option<Vec<_>>>()?;
        let skin_index = joints
            .iter()
            .map(|joint| skin.joints.iter().position(|j| j == joint))
            .collect::<Option<Vec<_>>>()?;
        let canonical = skin_index
            .iter()
            .map(|&i| canonical_all.get(i).copied())
            .collect::<Option<Vec<_>>>()?;
        let parents = joints
            .iter()
            .map(|joint| {
                let parent = parents.get(*joint).ok()?.parent();
                joints.iter().position(|j| *j == parent)
            })
            .collect();
        Some(Skeleton {
            joints,
            skin_index,
            parents,
            canonical_handle: skin.inverse_bindposes.clone(),
            canonical,
            skin_ib: canonical_all.to_vec(),
        })
    }
}

/// Clips carry the canonical pelvis height; a taller or longer-legged look scales it.
fn insert_pelvis(
    commands: &mut Commands,
    skeleton: &Skeleton,
    sidecar: &Sidecar,
    rig: &RigPose,
    transforms: &Query<&mut Transform>,
) {
    let Some(j) = sidecar.joints.iter().position(|name| name == "pelvis") else {
        return;
    };
    let pelvis = skeleton.joints[j];
    if (rig.pelvis_factor - 1.0).abs() < 1e-4 {
        return;
    }
    let rest = transforms
        .get(pelvis)
        .map_or(Vec3::ZERO, |tf| tf.translation);
    commands.entity(pelvis).insert(PelvisScale {
        factor: rig.pelvis_factor,
        written: Some(rest),
    });
}
