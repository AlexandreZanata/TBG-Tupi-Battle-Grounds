//! First-person visibility for the local skinned human, preserving the authored arms and their IK.

use super::Look;
use crate::{
    assets::AimBones,
    game::{avatar::AvatarTarget, riders::Equipped, scene::Pooled, settings::SettingsState},
};
use bevy::{
    mesh::{Indices, VertexAttributeValues, skinning::SkinnedMesh},
    prelude::*,
};

#[derive(Component)]
pub(super) struct FirstPersonSkin;

#[derive(Default)]
pub(super) struct BodyMask {
    owner: Option<Entity>,
    parts: Vec<(Entity, Handle<Mesh>)>,
    waiting_for_mesh: bool,
    variants: std::collections::HashMap<AssetId<Mesh>, Handle<Mesh>>,
}
/// ADR-0048: whether a part still shows the variant masked from its original. A re-dress (a
/// piece worn or removed) swaps the part's mesh for a new bake, which is masked afresh; the old
/// original must never come back over it.
fn masked(
    state: &BodyMask,
    skins: &Query<(&SkinnedMesh, &mut Mesh3d)>,
    part: Entity,
    original: &Handle<Mesh>,
) -> bool {
    skins.get(part).is_ok_and(|(_, mesh)| {
        state
            .variants
            .get(&original.id())
            .is_some_and(|variant| variant.id() == mesh.0.id())
    })
}

pub(super) fn mask(
    mut commands: Commands,
    look: Res<Look>,
    settings: Res<SettingsState>,
    avatars: Query<(Entity, &AvatarTarget, Option<&Equipped>), Without<Pooled>>,
    bones: Query<&AimBones>,
    new_skins: Query<(), Added<SkinnedMesh>>,
    children: Query<&Children>,
    mut skins: Query<(&SkinnedMesh, &mut Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut state: Local<BodyMask>,
) {
    let show_first = if settings.camera.transition_ms <= 0.1 {
        look.first
    } else {
        look.blend > 0.75
    };
    if !show_first && state.owner.is_none() {
        return;
    }
    let human = avatars
        .iter()
        .find(|(_, a, _)| a.local && show_first)
        .and_then(|(id, a, e)| {
            if a.on_foot {
                Some(id)
            } else {
                e.and_then(|e| e.rider_human)
            }
        });
    if human.is_some()
        && state.owner == human
        && !state.parts.is_empty()
        && !state.waiting_for_mesh
        && new_skins.is_empty()
        && state
            .parts
            .iter()
            .all(|(part, original)| masked(&state, &skins, *part, original))
    {
        return;
    }
    if state.owner != human {
        for (part, original) in std::mem::take(&mut state.parts) {
            if !masked(&state, &skins, part, &original) {
                continue;
            }
            if let Ok((_, mut handle)) = skins.get_mut(part) {
                handle.0 = original;
                commands.entity(part).remove::<FirstPersonSkin>();
            }
        }
        state.owner = human;
    }
    let Some((owner, rig)) = human.and_then(|e| bones.get(e).ok().map(|rig| (e, rig))) else {
        return;
    };
    state.waiting_for_mesh = false;
    let parts = std::mem::take(&mut state.parts);
    let kept = parts
        .into_iter()
        .filter(|(part, original)| masked(&state, &skins, *part, original))
        .collect();
    state.parts = kept;
    for part in children.iter_descendants(owner) {
        if state.parts.iter().any(|(masked, _)| *masked == part) {
            continue;
        }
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
            let Some(source) = meshes.get(&original) else {
                state.waiting_for_mesh = true;
                continue;
            };
            let Some(masked) = without_face(source, [head, neck]) else {
                continue;
            };
            let masked = meshes.add(masked);
            state.variants.insert(original.id(), masked.clone());
            masked
        };
        current.0 = variant;
        commands.entity(part).insert(FirstPersonSkin);
        state.parts.push((part, original));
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
