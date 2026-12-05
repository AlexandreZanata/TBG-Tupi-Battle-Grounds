//! Bind the farm workers' published rigs and layer their station gestures over idle.

use bevy::prelude::*;

use crate::assets::{AimBones, AssetInstance};
use crate::game::avatar::AvatarTarget;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Role {
    Grower,
    Storekeeper,
    Carter,
}

impl Role {
    pub(super) fn from_definition(id: &str) -> Option<Self> {
        match id {
            "farmer-grower" => Some(Self::Grower),
            "farmer-storekeeper" => Some(Self::Storekeeper),
            "farmer-carter" => Some(Self::Carter),
            _ => None,
        }
    }

    pub(super) fn asset(self) -> &'static str {
        match self {
            Self::Grower => "farmer_grower",
            Self::Storekeeper => "farmer_storekeeper",
            Self::Carter => "farmer_carter",
        }
    }

    /// Shoulder, elbow, spine and head angles for tending rows, sorting bags or securing cargo.
    fn angles(self, time: f32) -> [Vec3; 6] {
        let (cadence, lean, reach, bend, turn) = match self {
            Self::Grower => (2.2, 0.26, 0.59, 0.41, 0.08),
            Self::Storekeeper => (1.65, 0.12, 0.35, 0.66, 0.21),
            Self::Carter => (2.65, 0.15, 0.47, 0.49, 0.14),
        };
        let wave = (time * cadence).sin();
        let lift = (time * cadence).cos();
        [
            Vec3::new(lean * (1.0 + 0.33 * wave), 0.0, turn * lift),
            Vec3::new(0.08 + 0.07 * wave, 0.0, 0.08 * lift),
            Vec3::new(-reach * (0.84 + 0.42 * wave), 0.06, 0.18),
            Vec3::new(bend * (1.0 - 0.5 * lift), 0.0, 0.0),
            Vec3::new(-reach * (0.84 - 0.42 * wave), -0.06, -0.18),
            Vec3::new(bend * (1.0 + 0.5 * lift), 0.0, 0.0),
        ]
    }
}

/// A decorative ranch worker's current chore (ADR-0051): the station gesture it borrows, or
/// none while it walks or watches. It replaces the authoritative work action farmers use.
#[derive(Component, Default)]
pub(in crate::game) struct Chores(pub(in crate::game) Option<Role>);

#[derive(Component)]
pub(in crate::game) struct WorkPose {
    role: Role,
    joints: [Entity; 6],
    previous: [Option<(Quat, Quat)>; 6],
    weight: f32,
}

pub(in crate::game) fn bind(
    mut commands: Commands,
    rigs: Query<(Entity, &AssetInstance, &AimBones, Has<Chores>), Changed<AimBones>>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (root, instance, bones, chores) in &rigs {
        let role = [Role::Grower, Role::Storekeeper, Role::Carter]
            .into_iter()
            .find(|role| role.asset() == instance.id.as_str());
        // Ranch workers of any outfit borrow the station gestures; their chore picks one.
        let Some(role) = role.or(chores.then_some(Role::Storekeeper)) else {
            continue;
        };
        let bone = |key| {
            children
                .iter_descendants(root)
                .find(|e| names.get(*e).is_ok_and(|name| name.as_str() == key))
        };
        if let (Some(upper), Some(fore)) = (bone("upperarm_r"), bone("forearm_r")) {
            commands.entity(root).insert(WorkPose {
                role,
                joints: [
                    bones.spine_01,
                    bones.head,
                    bones.upperarm_l,
                    bones.forearm_l,
                    upper,
                    fore,
                ],
                previous: [None; 6],
                weight: 0.0,
            });
        }
    }
}

pub(in crate::game) fn work(
    time: Res<Time>,
    mut workers: Query<(
        Entity,
        Option<&AvatarTarget>,
        Option<&Chores>,
        &mut WorkPose,
    )>,
    mut transforms: Query<&mut Transform>,
) {
    for (entity, target, chores, mut pose) in &mut workers {
        let chore = chores.and_then(|c| c.0);
        let working = target.is_some_and(|t| t.action == 9) || chore.is_some();
        if let Some(role) = chore {
            pose.role = role;
        }
        if !working && pose.weight == 0.0 {
            continue;
        }
        let step = time.delta_secs() * 5.0;
        pose.weight = if working {
            (pose.weight + step).min(1.0)
        } else {
            (pose.weight - step).max(0.0)
        };
        let seed = target.map_or(u64::from(entity.index_u32()), |t| t.key.0);
        let angles = pose.role.angles(time.elapsed_secs() + (seed % 7) as f32);
        for (i, a) in angles.into_iter().enumerate() {
            let Ok(mut bone) = transforms.get_mut(pose.joints[i]) else {
                continue;
            };
            // Idle clips may omit stationary bones. Remove just our own preceding offset.
            if let Some((prior, offset)) = pose.previous[i]
                && bone.rotation.dot(prior).abs() > 0.999999
            {
                bone.rotation *= offset.inverse();
            }
            let v = a * pose.weight;
            let offset = Quat::from_euler(EulerRot::XYZ, v.x, v.y, v.z);
            bone.rotation *= offset;
            pose.previous[i] = Some((bone.rotation, offset));
        }
    }
}
