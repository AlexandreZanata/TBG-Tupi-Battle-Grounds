//! One pick rig per avatar: the lobes of its own skinned meshes, fitted once per mesh asset and
//! shared by every instance, tied to that instance's joints. Rebuilt when skinned parts change
//! (a rider mounts, a level of detail swaps). Presentation only.

use std::{collections::HashMap, sync::Arc};

use bevy::{
    camera::primitives::Aabb,
    math::Affine3A,
    mesh::{
        VertexAttributeValues,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    prelude::*,
};

use super::lobe::{self, Lobe};
use crate::{
    assets::{AssetInstance, InstanceState},
    game::avatar::AvatarTarget,
};

/// Rigs built per frame at most, so a crowd arriving at once spreads its one-time fits.
const BUILDS_PER_FRAME: usize = 4;
/// Ancestors searched from a new skinned part up to its avatar.
const MAX_DEPTH: usize = 24;

#[derive(Component)]
pub(in crate::game) struct PickRig {
    /// Each lobe and the node (a joint, or a rigid mesh) that carries it.
    pub(super) lobes: Vec<(Entity, Lobe)>,
    /// Center and radius around every lobe at build time, in the avatar's own frame.
    pub(super) bound: (Vec3, f32),
}

/// The renderable parts under an avatar: a mesh, its skin if it has one, and its bound.
type Parts<'w, 's> = Query<
    'w,
    's,
    (
        &'static Mesh3d,
        Option<&'static SkinnedMesh>,
        Option<&'static Aabb>,
    ),
>;

/// Lobes per mesh asset, by joint index into that mesh's skin.
#[derive(Resource, Default)]
pub(in crate::game) struct FittedMeshes(HashMap<AssetId<Mesh>, Arc<[(u16, Lobe)]>>);

impl FittedMeshes {
    /// The mesh's joint lobes; `None` while its data is still loading.
    fn get(
        &mut self,
        mesh: &Mesh3d,
        skin: &SkinnedMesh,
        meshes: &Assets<Mesh>,
        bindposes: &Assets<SkinnedMeshInverseBindposes>,
    ) -> Option<Arc<[(u16, Lobe)]>> {
        if let Some(found) = self.0.get(&mesh.id()) {
            return Some(found.clone());
        }
        if self.0.len() > 256 {
            self.0.retain(|id, _| meshes.contains(*id));
        }
        let data = meshes.get(&mesh.0)?;
        let poses = bindposes.get(&skin.inverse_bindposes)?;
        let lobes: Arc<[(u16, Lobe)]> = fit_mesh(data, poses).into();
        self.0.insert(mesh.id(), lobes.clone());
        Some(lobes)
    }
}

/// Group each vertex under the joint that moves it most, then fit that joint's lobes in its own
/// frame. A mesh whose data went to the render world yields nothing (its bounds stand in).
fn fit_mesh(mesh: &Mesh, poses: &[Mat4]) -> Vec<(u16, Lobe)> {
    let (
        Ok(VertexAttributeValues::Float32x3(positions)),
        Ok(VertexAttributeValues::Uint16x4(joints)),
        Ok(VertexAttributeValues::Float32x4(weights)),
    ) = (
        mesh.try_attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.try_attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
        mesh.try_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
    )
    else {
        return Vec::new();
    };
    let mut carried: Vec<Vec<Vec3>> = vec![Vec::new(); poses.len()];
    for ((position, joint), weight) in positions.iter().zip(joints).zip(weights) {
        let strongest = (0..4)
            .max_by(|a, b| weight[*a].total_cmp(&weight[*b]))
            .unwrap_or(0);
        if let Some(points) = carried.get_mut(usize::from(joint[strongest])) {
            points.push(Vec3::from_array(*position));
        }
    }
    let mut lobes = Vec::new();
    for (joint, (points, pose)) in carried.iter().zip(poses).enumerate() {
        let joint_from_model = Affine3A::from_mat4(*pose);
        lobes.extend(
            lobe::fit(points)
                .into_iter()
                .map(|lobe| (joint as u16, joint_from_model * lobe)),
        );
    }
    lobes
}

/// An axis-aligned mesh bound as the ellipsoid inside it, carried by the mesh entity.
fn inscribed(aabb: &Aabb) -> Lobe {
    Affine3A::from_mat3_translation(
        Mat3::from_diagonal(Vec3::from(aabb.half_extents).max(Vec3::splat(0.02))),
        Vec3::from(aabb.center),
    )
}

#[allow(clippy::type_complexity)]
pub(in crate::game) fn build(
    mut commands: Commands,
    mut fitted: ResMut<FittedMeshes>,
    avatars: Query<
        (Entity, &AssetInstance, &GlobalTransform),
        (With<AvatarTarget>, Without<PickRig>),
    >,
    children: Query<&Children>,
    parts: Parts,
    nodes: Query<&GlobalTransform>,
    meshes: Res<Assets<Mesh>>,
    bindposes: Res<Assets<SkinnedMeshInverseBindposes>>,
) {
    let mut built = 0;
    for (root, instance, placed) in &avatars {
        if built == BUILDS_PER_FRAME {
            break;
        }
        if !matches!(
            instance.state,
            InstanceState::Ready | InstanceState::Fallback(_)
        ) {
            continue;
        }
        let mut source = Sources {
            fitted: &mut fitted,
            parts: &parts,
            meshes: &meshes,
            bindposes: &bindposes,
        };
        let Some(lobes) = source.lobes(children.iter_descendants(root)) else {
            continue;
        };
        let bound = enclose(&lobes, placed, &nodes);
        commands.entity(root).insert(PickRig { lobes, bound });
        built += 1;
    }
}

struct Sources<'a, 'w, 's> {
    fitted: &'a mut FittedMeshes,
    parts: &'a Parts<'w, 's>,
    meshes: &'a Assets<Mesh>,
    bindposes: &'a Assets<SkinnedMeshInverseBindposes>,
}

impl Sources<'_, '_, '_> {
    /// Every lobe under an avatar; `None` while a part is still loading or unmeasured. Rigid
    /// meshes count only on an avatar with no skin at all (a static model), so a carried weapon
    /// or saddle does not widen a skinned body.
    fn lobes(&mut self, descendants: impl Iterator<Item = Entity>) -> Option<Vec<(Entity, Lobe)>> {
        let mut skinned = Vec::new();
        let mut rigid = Vec::new();
        for node in descendants {
            let Ok((mesh, skin, aabb)) = self.parts.get(node) else {
                continue;
            };
            match skin {
                Some(skin) => {
                    let lobes = self.fitted.get(mesh, skin, self.meshes, self.bindposes)?;
                    if lobes.is_empty() {
                        skinned.push((node, inscribed(aabb?)));
                    }
                    skinned.extend(lobes.iter().filter_map(|(joint, lobe)| {
                        Some((*skin.joints.get(usize::from(*joint))?, *lobe))
                    }));
                }
                None => rigid.push((node, inscribed(aabb?))),
            }
        }
        Some(if skinned.is_empty() { rigid } else { skinned })
    }
}

/// A sphere around every lobe as placed now, in the avatar's frame.
fn enclose(
    lobes: &[(Entity, Lobe)],
    placed: &GlobalTransform,
    nodes: &Query<&GlobalTransform>,
) -> (Vec3, f32) {
    let avatar_from_world = placed.affine().inverse();
    let spheres: Vec<(Vec3, f32)> = lobes
        .iter()
        .filter_map(|(node, lobe)| {
            let local = avatar_from_world * nodes.get(*node).ok()?.affine() * *lobe;
            Some((Vec3::from(local.translation), lobe::reach_of(&local)))
        })
        .filter(|(center, reach)| center.is_finite() && reach.is_finite())
        .collect();
    let (min, max) = spheres.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(min, max), (center, reach)| (min.min(*center - *reach), max.max(*center + *reach)),
    );
    if spheres.is_empty() {
        return (Vec3::ZERO, 0.0);
    }
    let center = (min + max) * 0.5;
    let radius = spheres
        .iter()
        .map(|(at, reach)| at.distance(center) + reach)
        .fold(0.0, f32::max);
    (center, radius)
}

/// A skinned part added under a built avatar (a rider, a level of detail) rebuilds its rig.
pub(in crate::game) fn invalidate(
    mut commands: Commands,
    added: Query<Entity, Added<SkinnedMesh>>,
    parents: Query<&ChildOf>,
    rigs: Query<(), With<PickRig>>,
) {
    for part in &added {
        if let Some(avatar) = parents
            .iter_ancestors(part)
            .take(MAX_DEPTH)
            .find(|ancestor| rigs.contains(*ancestor))
        {
            commands.entity(avatar).remove::<PickRig>();
        }
    }
}
