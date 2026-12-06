//! Dresses a rigged body: its shape baked into shared mesh copies and its skin material
//! (ADR-0047 §2, §4). Runs once per bound scene and again in place whenever its recipe or attire
//! changes. ADR-0056: the body drops the triangles its worn pieces cover.

use bevy::{mesh::skinning::SkinnedMesh, prelude::*};

use super::bake::{Displacement, bake_body, hide_triangles, slab_extent};
use super::bind::{LookRig, RigBase, RiggedLook};
use super::cache::{LookCache, LookKey};
use super::family::IdentityFamily;
use super::material::{HumanSkin, SkinMaterial, skin_uniform};
use super::modules::LookModule;
use super::sidecar::{LODS, Sidecar};
use super::wear::{Attire, joint_region};
use super::{AppearanceLook, BodyMetrics};
use crate::assets::{
    AimBones, AnimationBinding, AssetInstance, AttachedTo, DisplacedSurface, InstanceState,
    ResolvedSockets,
};

/// On a look's root once its body meshes and skin material are in place.
#[derive(Component)]
pub struct BodyDressed;

/// The published primitive and material a dressed body mesh was baked from, so a later look or
/// attire bakes from the canonical body again rather than from the previous look.
#[derive(Component, Clone)]
pub(super) struct CanonicalBody {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

/// A recipe or attire changed on a live body. The bound scene is re-posed in place and dressed
/// again, so the body keeps its clip and never shows its bind pose (the character creator edits
/// looks every frame). Only a body that cannot be re-posed drops its scene and binds afresh, the
/// way a LOD switch rebinds (attachments wait hidden until the new sockets resolve).
pub(super) fn redress_on_change(
    mut commands: Commands,
    mut changed: Query<
        (
            Entity,
            &AppearanceLook,
            Option<&Attire>,
            &RiggedLook,
            Option<&RigBase>,
            Option<&BodyMetrics>,
            &mut AssetInstance,
        ),
        Or<(Changed<AppearanceLook>, Changed<Attire>)>,
    >,
    attachments: Query<(Entity, &AttachedTo)>,
    mut rig: LookRig,
    mut transforms: Query<&mut Transform>,
    mut aims: Query<&mut AimBones>,
) {
    for (entity, look, attire, rigged, base, metrics, mut instance) in &mut changed {
        if rigged.look == look.0 && rigged.attire == attire.copied().unwrap_or_default() {
            continue;
        }
        let girth = metrics.map_or(1.0, |metrics| metrics.girth);
        if let Some(base) = base
            && rig.restyle(
                &mut commands,
                entity,
                (base, rigged.scene, girth),
                &mut transforms,
            )
        {
            if let Ok(mut aim) = aims.get_mut(entity) {
                refit_limbs(&mut aim, &transforms.as_readonly());
            }
            // Modules stay until their replacements spawn, so hair never blinks off.
            commands
                .entity(entity)
                .remove::<(BodyDressed, super::modules::ModulesDressed)>();
            continue;
        }
        for (attachment, attached) in &attachments {
            if attached.owner == entity {
                commands
                    .entity(attachment)
                    .insert((ChildOf(entity), Visibility::Hidden));
            }
        }
        commands.entity(rigged.scene).despawn();
        commands.entity(entity).remove::<(
            RiggedLook,
            RigBase,
            BodyDressed,
            BodyMetrics,
            super::modules::ModulesDressed,
            super::modules::ModuleLoads,
            AnimationBinding,
            ResolvedSockets,
            AimBones,
        )>();
        instance.state = InstanceState::Loading;
    }
}

/// Limb lengths that aim and IK read, measured again on the re-posed joints the way scene
/// binding measures them.
fn refit_limbs(aim: &mut AimBones, transforms: &Query<&Transform>) {
    let length = |joint: Entity, fallback: f32| {
        transforms
            .get(joint)
            .ok()
            .map(|transform| transform.translation.length())
            .filter(|length| *length > 0.05)
            .unwrap_or(fallback)
    };
    aim.thigh_len = length(aim.shin_l, aim.thigh_len);
    aim.shin_len = length(aim.foot_l, aim.shin_len);
    aim.upperarm_len = length(aim.forearm_l, aim.upperarm_len);
    aim.forearm_len = length(aim.hand_l, aim.forearm_len);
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
    mut rigged: Query<(Entity, &RiggedLook, Option<&mut BodyMetrics>), Without<BodyDressed>>,
    children: Query<&Children>,
    bodies: Query<
        (
            &Mesh3d,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&DisplacedSurface>,
            Option<&CanonicalBody>,
            &SkinnedMesh,
        ),
        Without<LookModule>,
    >,
    names: Query<&Name>,
    mut wardrobe: Wardrobe,
) {
    let Some(family) = family.filter(|family| family.ready(&sidecars)) else {
        return;
    };
    let Some(sidecar) = family.sidecar(&sidecars) else {
        return;
    };
    for (root, look, mut metrics) in &mut rigged {
        let key = look.look.encode();
        let mask = look
            .attire
            .hidden_mask(&|id| sidecar.modules.contains_key(id));
        let mut displacements: [Option<Displacement>; LODS] = Default::default();
        for entity in children.iter_descendants(look.scene) {
            let Ok((mesh, material, parked, canonical, skin)) = bodies.get(entity) else {
                continue;
            };
            // A body dressed before bakes from what it was published as, not its last look. One
            // whose published material an effect stands in for (ADR-0061) is dressed from the
            // parked handle, so a body that arrives through a gateway still gets its skin.
            let published = material
                .map(|material| &material.0)
                .or(parked.map(|parked| &parked.0));
            let canonical = canonical.cloned().or_else(|| {
                published.map(|material| CanonicalBody {
                    mesh: mesh.0.clone(),
                    material: material.clone(),
                })
            });
            let Some(canonical) = canonical else {
                continue;
            };
            // The body's own joints, flagged where a worn piece hides their region.
            let hidden: Vec<bool> = skin
                .joints
                .iter()
                .map(|joint| {
                    names
                        .get(*joint)
                        .ok()
                        .and_then(|name| joint_region(name.as_str()))
                        .is_some_and(|bit| mask & bit != 0)
                })
                .collect();
            let Some(baked) = wardrobe.body_mesh(
                (&key, mask, &hidden),
                &canonical.mesh,
                sidecar,
                look,
                &mut displacements,
            ) else {
                continue;
            };
            if let Some(metrics) = metrics.as_deref_mut()
                && let Some(girth) = wardrobe.girth(&canonical.mesh, &baked, sidecar)
            {
                metrics.girth = girth;
            }
            let skin = wardrobe.skin(&key, &canonical.material, look, &family, sidecar);
            commands
                .entity(entity)
                .insert((Mesh3d(baked), MeshMaterial3d(skin), canonical))
                .remove::<(MeshMaterial3d<StandardMaterial>, DisplacedSurface)>();
        }
        commands.entity(root).insert(BodyDressed);
    }
}

/// Height of the waist slab over the canonical pelvis joint, and its half thickness (metres).
const WAIST_ABOVE_PELVIS: f32 = 0.1;
const WAIST_SLAB: f32 = 0.04;
/// Girth stays within what the bulk budgets can produce, so a bad mesh never inflates volumes.
const GIRTH_RANGE: (f32, f32) = (0.8, 1.7);

impl Wardrobe<'_> {
    /// Waist width and depth of the baked body over the canonical one, averaged.
    fn girth(&self, base: &Handle<Mesh>, baked: &Handle<Mesh>, sidecar: &Sidecar) -> Option<f32> {
        let pelvis = sidecar.joints.iter().position(|name| name == "pelvis")?;
        let waist = sidecar.rest.get(pelvis)?.y + WAIST_ABOVE_PELVIS;
        let before = slab_extent(self.meshes.get(base)?, waist, WAIST_SLAB)?;
        let after = slab_extent(self.meshes.get(baked)?, waist, WAIST_SLAB)?;
        let ratio = 0.5 * (after.x / before.x + after.y / before.y.max(1e-3));
        Some(ratio.clamp(GIRTH_RANGE.0, GIRTH_RANGE.1))
    }

    /// The look's copy of a canonical body primitive, without the triangles its attire hides;
    /// `None` for any other skinned primitive.
    fn body_mesh(
        &mut self,
        (key, mask, hidden): (&LookKey, u16, &[bool]),
        base: &Handle<Mesh>,
        sidecar: &Sidecar,
        look: &RiggedLook,
        displacements: &mut [Option<Displacement>; LODS],
    ) -> Option<Handle<Mesh>> {
        if let Some(baked) = self.cache.meshes.get(&(*key, mask, base.id())) {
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
        let baked = hide_triangles(&baked, hidden).unwrap_or(baked);
        let handle = self.meshes.add(baked);
        self.cache
            .meshes
            .insert((*key, mask, base.id()), handle.clone());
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
