//! Animate named eyelid morphs on near humanoid models across all presentations.

use super::AssetInstance;
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct Eyelids {
    left: usize,
    right: usize,
    offset: f32,
}

pub(super) fn bind(
    mut commands: Commands,
    meshes: Res<Assets<Mesh>>,
    parents: Query<&ChildOf>,
    instances: Query<(), With<AssetInstance>>,
    faces: Query<(Entity, &MorphWeights), Added<MorphWeights>>,
) {
    for (entity, face) in &faces {
        let Some(names) = face
            .first_mesh()
            .and_then(|handle| meshes.get(handle))
            .and_then(|mesh| mesh.try_morph_target_names().ok().flatten())
        else {
            continue;
        };
        let index = |name| {
            names
                .iter()
                .take(face.weights().len())
                .position(|candidate| candidate == name)
        };
        let (Some(left), Some(right)) = (index("BlinkLeft"), index("BlinkRight")) else {
            continue;
        };
        let Some(owner) = parents
            .iter_ancestors(entity)
            .find(|parent| instances.contains(*parent))
        else {
            continue;
        };
        // Another client or a LOD change can retire this face before commands apply.
        commands.entity(entity).try_insert(Eyelids {
            left,
            right,
            offset: (owner.to_bits() % 101) as f32 * 0.075,
        });
    }
}

pub(super) fn animate(
    time: Res<Time>,
    mut faces: Query<(&Eyelids, &mut MorphWeights, &InheritedVisibility)>,
) {
    for (lids, mut face, visible) in &mut faces {
        if !visible.get() {
            continue;
        }
        // Two differently spaced blinks per cycle, with a faster close than open.
        let phase = (time.elapsed_secs() + lids.offset) % 8.23;
        let t = if phase >= 3.72 { phase - 3.72 } else { phase };
        let travel = (t / 0.072).min((0.205 - t) / 0.133).clamp(0.0, 1.0);
        let amount = travel * travel * (3.0 - 2.0 * travel);
        if face.weights()[lids.left] != amount {
            let weights = face.weights_mut();
            weights[lids.left] = amount;
            weights[lids.right] = amount;
        }
    }
}
