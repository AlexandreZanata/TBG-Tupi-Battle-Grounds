//! Applies a look's skeleton to its freshly spawned body scene (ADR-0047 §3), inside scene binding
//! and before any bone length is measured, so aim, IK and grips see the look's limbs. The published
//! skeleton is kept on the root ([`RigBase`]) so a changed look re-poses the same scene in place.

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
    /// ADR-0056: the worn pieces the scene is dressed with.
    pub attire: Attire,
    pub shape: Shape,
    /// Joint entities in sidecar order.
    pub joints: Vec<Entity>,
    /// The look's inverse binds in sidecar order.
    pub inverse_bindposes: Vec<Mat4>,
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
        let Some(base) = rig_base(
            sidecar,
            nodes,
            parents,
            &transforms.as_readonly(),
            &self.skins.as_readonly(),
            &self.bindposes,
        ) else {
            warn!("identity: {root}'s skin does not match the identity sidecar");
            return;
        };
        let Some(posed) = pose(
            sidecar,
            &base,
            &look,
            transforms,
            &mut self.skins,
            &mut self.bindposes,
        ) else {
            return;
        };
        // A new scene (first spawn or a LOD switch) is dressed afresh.
        let attire = self.attires.get(root).copied().unwrap_or_default();
        commands
            .entity(root)
            .remove::<(BodyDressed, ModulesDressed, ModuleLoads)>();
        settle(commands, root, nodes.scene, look, attire, posed, 1.0);
        commands.entity(root).insert(base);
    }

    /// Re-poses an already bound scene for `root`'s changed look, in place: the joints keep
    /// their entities and their clip, so the body never falls back to its bind pose. Returns
    /// false when it cannot (no family, or targets that do not fit); the caller then respawns.
    pub fn restyle(
        &mut self,
        commands: &mut Commands,
        root: Entity,
        (base, scene, girth): (&RigBase, Entity, f32),
        transforms: &mut Query<&mut Transform>,
    ) -> bool {
        let Ok(look) = self.looks.get(root).map(|look| look.0) else {
            return false;
        };
        let Some(sidecar) = self
            .family
            .as_deref()
            .and_then(|f| f.sidecar(&self.sidecars))
        else {
            return false;
        };
        let Some(posed) = pose(
            sidecar,
            base,
            &look,
            transforms,
            &mut self.skins,
            &mut self.bindposes,
        ) else {
            return false;
        };
        let attire = self.attires.get(root).copied().unwrap_or_default();
        settle(commands, root, scene, look, attire, posed, girth);
        true
    }
}

/// The body scene's skin as published, resolved against the sidecar's joint order and kept on
/// the look's root, so a changed look rewrites the same joints instead of respawning the scene.
#[derive(Component, Clone, Debug)]
pub struct RigBase {
    /// Joint entities in sidecar order.
    joints: Vec<Entity>,
    /// Sidecar joint index to skin joint index.
    skin_index: Vec<usize>,
    parents: Vec<Option<usize>>,
    /// Canonical inverse binds in sidecar order.
    canonical: Vec<Mat4>,
    /// Canonical inverse binds in skin order.
    skin_ib: Vec<Mat4>,
    /// Published local translations of the joints, in sidecar order.
    local: Vec<Vec3>,
    /// ART-007 socket nodes with their published local translations.
    sockets: Vec<(Entity, Vec3)>,
    /// The body's skinned primitives (module skins are bound by `modules`).
    skins: Vec<Entity>,
    pelvis: Option<usize>,
}

fn rig_base(
    sidecar: &Sidecar,
    nodes: &SceneNodes,
    parents: &Query<&ChildOf>,
    transforms: &Query<&Transform>,
    skins: &Query<&SkinnedMesh>,
    bindposes: &Assets<SkinnedMeshInverseBindposes>,
) -> Option<RigBase> {
    let skin = nodes.descendants.iter().find_map(|e| skins.get(*e).ok())?;
    let canonical_handle = skin.inverse_bindposes.clone();
    let canonical_all = bindposes.get(&canonical_handle)?;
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
    let parent_index = joints
        .iter()
        .map(|joint| {
            let parent = parents.get(*joint).ok()?.parent();
            joints.iter().position(|j| *j == parent)
        })
        .collect();
    let local = |entity: &Entity| {
        transforms
            .get(*entity)
            .map_or(Vec3::ZERO, |t| t.translation)
    };
    Some(RigBase {
        local: joints.iter().map(local).collect(),
        sockets: nodes.sockets.iter().map(|s| (*s, local(s))).collect(),
        skins: nodes
            .descendants
            .iter()
            .filter(|e| {
                skins
                    .get(**e)
                    .is_ok_and(|skin| skin.inverse_bindposes == canonical_handle)
            })
            .copied()
            .collect(),
        pelvis: sidecar.joints.iter().position(|name| name == "pelvis"),
        joints,
        skin_index,
        parents: parent_index,
        canonical,
        skin_ib: canonical_all.to_vec(),
    })
}

/// A look's skeleton written onto bound joints.
struct Posed {
    shape: Shape,
    rig: RigPose,
    joints: Vec<Entity>,
    /// The pelvis joint and its new rest translation.
    pelvis: Option<(Entity, Vec3)>,
}

/// Writes the look's rest translations onto the published joints and sockets and points the
/// body's skins at the look's inverse binds.
fn pose(
    sidecar: &Sidecar,
    base: &RigBase,
    look: &CharacterAppearance,
    transforms: &mut Query<&mut Transform>,
    skins: &mut Query<&mut SkinnedMesh>,
    bindposes: &mut Assets<SkinnedMeshInverseBindposes>,
) -> Option<Posed> {
    let shape = Shape::new(look, catalog(), sidecar);
    let rig = RigPose::compute(sidecar, &base.canonical, &base.parents, &shape)?;
    let rest = |j: usize| rig.local_translation(j, base.parents[j], base.local[j]);
    for (j, entity) in base.joints.iter().enumerate() {
        if let Ok(mut transform) = transforms.get_mut(*entity) {
            transform.translation = rest(j);
        }
    }
    for (socket, local) in &base.sockets {
        // A socket that is itself a joint scales from the look's rest, like any other socket.
        let start = base
            .joints
            .iter()
            .position(|joint| joint == socket)
            .map_or(*local, rest);
        if let Ok(mut transform) = transforms.get_mut(*socket) {
            transform.translation = start * rig.scale;
        }
    }
    let mut skin_order = base.skin_ib.clone();
    for (j, &i) in base.skin_index.iter().enumerate() {
        skin_order[i] = rig.inverse_bindposes[j];
    }
    let handle = bindposes.add(SkinnedMeshInverseBindposes::from(skin_order));
    for entity in &base.skins {
        if let Ok(mut skin) = skins.get_mut(*entity) {
            skin.inverse_bindposes = handle.clone();
        }
    }
    let pelvis = base.pelvis.map(|j| (base.joints[j], rest(j)));
    Some(Posed {
        shape,
        rig,
        joints: base.joints.clone(),
        pelvis,
    })
}

/// Records a posed look on its root: metrics, the rigged look and the clips' pelvis scale.
fn settle(
    commands: &mut Commands,
    root: Entity,
    scene: Entity,
    look: CharacterAppearance,
    attire: Attire,
    posed: Posed,
    girth: f32,
) {
    let Posed {
        shape,
        rig,
        joints,
        pelvis,
    } = posed;
    if let Some((pelvis, rest)) = pelvis {
        // Clips carry the canonical pelvis height; a taller or longer-legged look scales it.
        if (rig.pelvis_factor - 1.0).abs() < 1e-4 {
            commands.entity(pelvis).remove::<PelvisScale>();
        } else {
            commands.entity(pelvis).insert(PelvisScale {
                factor: rig.pelvis_factor,
                written: Some(rest),
            });
        }
    }
    commands.entity(root).insert((
        BodyMetrics {
            scale: rig.scale,
            leg_ratio: shape.leg_ratio,
            pelvis_factor: rig.pelvis_factor,
            height_m: shape.height_m,
            // Measured on the baked body by `dress`.
            girth,
        },
        RiggedLook {
            scene,
            look,
            attire,
            shape,
            joints,
            inverse_bindposes: rig.inverse_bindposes,
        },
    ));
}
