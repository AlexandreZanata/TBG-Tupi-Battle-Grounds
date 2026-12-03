//! First-person visibility for the local skinned human, preserving the authored arms and their IK.

use super::Look;
use crate::{
    assets::AimBones,
    game::{avatar::AvatarTarget, riders::Equipped, scene::Pooled},
};
use bevy::{
    mesh::{Indices, VertexAttributeValues, skinning::SkinnedMesh},
    prelude::*,
};

#[derive(Component)]
pub(super) struct FirstPersonSkin;

#[derive(Default)]
pub(super) struct BodyMask {
    bound: Option<(Entity, Entity, Handle<Mesh>)>,
    variants: std::collections::HashMap<AssetId<Mesh>, Handle<Mesh>>,
}
pub(super) fn mask(
    mut commands: Commands,
    look: Res<Look>,
    avatars: Query<(Entity, &AvatarTarget, Option<&Equipped>), Without<Pooled>>,
    bones: Query<&AimBones>,
    children: Query<&Children>,
    mut skins: Query<(&SkinnedMesh, &mut Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut state: Local<BodyMask>,
) {
    if !look.first && state.bound.is_none() {
        return;
    }
    let human = avatars
        .iter()
        .find(|(_, a, _)| a.local && look.first)
        .and_then(|(id, a, e)| {
            if a.on_foot {
                Some(id)
            } else {
                e.and_then(|e| e.rider_human)
            }
        });
    if let Some((owner, part, original)) = &state.bound {
        if human == Some(*owner) && skins.contains(*part) {
            return;
        }
        if let Ok((_, mut handle)) = skins.get_mut(*part) {
            handle.0 = original.clone();
            commands.entity(*part).remove::<FirstPersonSkin>();
        }
        state.bound = None;
    }
    let Some((owner, rig)) = human.and_then(|e| bones.get(e).ok().map(|rig| (e, rig))) else {
        return;
    };
    for part in children.iter_descendants(owner) {
        let Ok((skin, mut current)) = skins.get_mut(part) else {
            continue;
        };
        let Some(head) = skin.joints.iter().position(|e| *e == rig.head) else {
            continue;
        };
        let Some(neck) = skin.joints.iter().position(|e| *e == rig.neck) else {
            continue;
        };
        let original = current.0.clone();
        let variant = if let Some(v) = state.variants.get(&original.id()) {
            v.clone()
        } else {
            let Some(masked) = meshes
                .get(&original)
                .and_then(|m| without_face(m, [head, neck]))
            else {
                continue;
            };
            let masked = meshes.add(masked);
            state.variants.insert(original.id(), masked.clone());
            masked
        };
        current.0 = variant;
        commands.entity(part).insert(FirstPersonSkin);
        state.bound = Some((owner, part, original));
        break;
    }
}
fn without_face(source: &Mesh, excluded: [usize; 2]) -> Option<Mesh> {
    let VertexAttributeValues::Uint16x4(joints) =
        source.try_attribute(Mesh::ATTRIBUTE_JOINT_INDEX).ok()?
    else {
        return None;
    };
    let VertexAttributeValues::Float32x4(weights) =
        source.try_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT).ok()?
    else {
        return None;
    };
    let mut indices = source.try_indices().ok()?.iter();
    let mut visible = Vec::new();
    while let (Some(a), Some(b), Some(c)) = (indices.next(), indices.next(), indices.next()) {
        let on_face = |i: usize| {
            joints[i]
                .iter()
                .zip(weights[i])
                .filter(|(j, _)| excluded.contains(&usize::from(**j)))
                .map(|(_, w)| w)
                .sum::<f32>()
                > 0.30
        };
        if ![a, b, c].iter().any(|i| on_face(*i)) {
            visible.extend([a as u32, b as u32, c as u32]);
        }
    }
    let mut result = source.clone();
    result.insert_indices(Indices::U32(visible));
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};
    #[test]
    fn face_crop_retains_the_original_remote_mesh_and_local_hand_triangle() {
        let mut source = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        source.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0f32; 3]; 6]);
        source.insert_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(
                vec![[4u16, 0, 0, 0]; 3]
                    .into_iter()
                    .chain(vec![[7u16, 0, 0, 0]; 3])
                    .collect(),
            ),
        );
        source.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1., 0., 0., 0.]; 6]);
        source.insert_indices(Indices::U16(vec![0, 1, 2, 3, 4, 5]));
        let clipped = without_face(&source, [4, 5]).unwrap();
        assert_eq!(
            clipped.indices().unwrap().iter().collect::<Vec<_>>(),
            [3, 4, 5]
        );
        assert_eq!(source.indices().unwrap().len(), 6);
    }
}
