//! Scene binding, bone-socket extraction, and placeholder fallback helpers (AF01).

use bevy::world_serialization::WorldInstanceReady;
use bevy::{gltf::GltfMaterialName, prelude::*};

use super::super::catalog::AssetCatalog;
use super::super::layers;
use super::{
    ARTICULATED_JOINTS, AimBones, AnimationBinding, ArticulatedJoint, ArticulatedJoints,
    AssetInstance, HandBones, InstanceState, InstanceSurfaces, Presentation, ResolvedSockets,
    digit_joint_names,
};

pub(super) fn spawn_placeholder(
    commands: &mut Commands,
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    commands.spawn((
        Presentation,
        ChildOf(parent),
        Mesh3d(meshes.add(Cuboid::new(0.6, 1.2, 0.6))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.0, 1.0),
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(0.0, 0.6, 0.0),
    ));
}

/// Runs once the scene exists: binds the animation graph and resolves sockets by name.
#[allow(clippy::too_many_arguments)]
pub(super) fn bind_scene(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    catalog: Res<AssetCatalog>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    names: Query<&Name>,
    targets: Query<(&Name, &bevy::animation::AnimationTargetId)>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    players: Query<(), With<AnimationPlayer>>,
    mut transforms: Query<&mut Transform>,
    materials: Query<(&MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>)>,
    mut instances: Query<&mut AssetInstance>,
    mut look_rig: crate::appearance::bind::LookRig,
) {
    let scene = ready.entity;
    let Ok(root) = parents.get(scene).map(ChildOf::parent) else {
        return;
    };
    let Ok(mut instance) = instances.get_mut(root) else {
        return;
    };
    let Some(entry) = catalog.entry(&instance.id) else {
        return;
    };
    let customized = entry.sockets.contains_key("saddle")
        || entry.asset_type == crate::assets::AssetType::Equipment;
    let mut surfaces = InstanceSurfaces::default();
    let mut by_name = std::collections::HashMap::new();
    let mut player = None;
    let descendants: Vec<Entity> = children.iter_descendants(scene).collect();
    for &entity in &descendants {
        if customized && let Ok((material, name)) = materials.get(entity) {
            surfaces.base.push(super::material::SurfaceSlot {
                entity,
                base: material.0.clone(),
                name: name.map(|name| name.0.clone()),
            });
        }
        if let Ok(name) = names.get(entity) {
            by_name.entry(name.as_str()).or_insert(entity);
        }
        if player.is_none() && players.contains(entity) {
            player = Some(entity);
        }
    }
    let mut sockets = ResolvedSockets::default();
    for (key, node) in &entry.sockets {
        let found = by_name.get(node.as_str()).copied();
        match found {
            Some(entity) => {
                sockets.entities.insert(key.clone(), entity);
            }
            None => sockets.missing.push(key.clone()),
        }
    }
    // A customized look rewrites the rest skeleton before any bone length below is measured.
    let socket_nodes: Vec<Entity> = sockets.entities.values().copied().collect();
    look_rig.apply(
        &mut commands,
        root,
        &crate::appearance::bind::SceneNodes {
            scene,
            descendants: &descendants,
            by_name: &by_name,
            sockets: &socket_nodes,
        },
        &parents,
        &mut transforms,
    );
    let transforms = transforms.as_readonly();
    if let (Some(player), Some((graph, nodes))) =
        (player, catalog.graph(&instance.id, instance.lod))
    {
        if graphs.get(graph).is_some_and(|g| g.mask_groups.is_empty())
            && let Some(graph) = graphs.get_mut(graph)
        {
            let bones = children.iter_descendants(scene).filter_map(|entity| {
                targets
                    .get(entity)
                    .ok()
                    .map(|(name, target)| (name.as_str(), *target))
            });
            layers::mask_strikes(graph.into_inner(), nodes, bones);
        }
        commands.entity(player).insert((
            AnimationGraphHandle(graph.clone()),
            AnimationTransitions::new(),
        ));
        const MANAGED: &[&str] = &[
            "idle",
            "graze",
            "breathe",
            "fast_walk",
            "drink",
            "neck_stretch",
            "look_around",
            "alert",
            "call",
            "tail_adjust",
            "head_shake",
            "sniff_ground",
            "feed",
            "roar",
            "stomp",
            "heavy_stomp",
            "bite",
            "heavy_bite",
            "tail_sweep",
            "walk",
            "run",
            "charge",
            "windup",
            "attack",
            "attack_low",
            "hit",
            "death",
            "mount",
            "dismount",
            "ride_idle",
            "ride_walk",
            "ride_run",
            "aim",
            "shoot",
            "reload",
            "ride_aim",
            "ride_shoot",
            "ride_reload",
        ];
        commands.entity(root).insert(AnimationBinding {
            managed_nodes: MANAGED
                .iter()
                .filter_map(|key| nodes.get(*key).copied())
                .collect(),
            player,
            nodes: nodes.clone(),
            current: None,
        });
    }
    let find_bone = |target_name: &str| by_name.get(target_name).copied();
    if let (Some(tail), Some(neck), Some(head)) = (
        find_bone("tail_01"),
        find_bone("neck_01").or_else(|| find_bone("neck")),
        find_bone("head"),
    ) {
        let leg = |a, b, c| Some([find_bone(a)?, find_bone(b)?, find_bone(c)?]);
        let long_tail = find_bone("tail_06").is_some();
        commands.entity(root).insert(super::AnimalChain {
            tail,
            neck,
            head,
            tail_mid: find_bone(if long_tail { "tail_03" } else { "tail_02" }),
            tail_tip: find_bone(if long_tail { "tail_06" } else { "tail_03" }),
            feet: [
                leg("shin_l", "foot_l", "toe_l"),
                leg("shin_r", "foot_r", "toe_r"),
                leg("forearm_l", "hand_l", "finger_l"),
                leg("forearm_r", "hand_r", "finger_r"),
            ],
        });
    }
    if let (
        Some(clavicle_l),
        Some(clavicle_r),
        Some(pelvis),
        Some(spine_01),
        Some(spine_02),
        Some(spine_03),
        Some(neck),
        Some(head),
        Some(thigh_l),
        Some(shin_l),
        Some(foot_l),
        Some(thigh_r),
        Some(shin_r),
        Some(foot_r),
        Some(upperarm_l),
        Some(forearm_l),
        Some(hand_l),
        Some(upperarm_r),
        Some(forearm_r),
        Some(hand_r),
    ) = (
        find_bone("clavicle_l"),
        find_bone("clavicle_r"),
        find_bone("pelvis"),
        find_bone("spine_01"),
        find_bone("spine_02"),
        find_bone("spine_03"),
        find_bone("neck"),
        find_bone("head"),
        find_bone("thigh_l"),
        find_bone("shin_l"),
        find_bone("foot_l"),
        find_bone("thigh_r"),
        find_bone("shin_r"),
        find_bone("foot_r"),
        find_bone("upperarm_l"),
        find_bone("forearm_l"),
        find_bone("hand_l"),
        find_bone("upperarm_r"),
        find_bone("forearm_r"),
        find_bone("hand_r"),
    ) {
        let len_of = |child: Entity, fallback: f32| {
            transforms
                .get(child)
                .ok()
                .map(|tf| tf.translation.length())
                .filter(|len| *len > 0.05)
                .unwrap_or(fallback)
        };
        commands.entity(root).insert(AimBones {
            clavicle_l,
            clavicle_r,
            pelvis,
            spine_01,
            spine_02,
            spine_03,
            neck,
            head,
            thigh_l,
            shin_l,
            foot_l,
            thigh_r,
            shin_r,
            foot_r,
            upperarm_l,
            forearm_l,
            hand_l,
            upperarm_r,
            forearm_r,
            hand_r,
            thigh_len: len_of(shin_l, 0.425),
            shin_len: len_of(foot_l, 0.415),
            upperarm_len: len_of(forearm_l, 0.290),
            forearm_len: len_of(hand_l, 0.255),
            // The bind pose's wrists: the neutral the anatomical wrist range is measured from.
            wrist_rest: [hand_l, hand_r].map(|hand| {
                transforms
                    .get(hand)
                    .map_or(Quat::IDENTITY, |tf| tf.rotation)
            }),
            arm_poles: [[upperarm_l, forearm_l], [upperarm_r, forearm_r]]
                .map(|bones| bones.map(|bone| elbow_pole(bone, scene, &parents, &transforms))),
        });
    }
    if let Some(hands) = hand_bones(&by_name) {
        commands.entity(root).insert(hands);
    }
    let joints = articulated_joints(&by_name, scene, &parents, &transforms);
    if !joints.joints.is_empty() {
        commands.entity(root).insert(joints);
    }
    commands.entity(root).insert(sockets);
    if customized {
        commands.entity(root).insert(surfaces);
    }
    instance.state = InstanceState::Ready;
}

/// All 30 digit joints of a `humanoid_v2` body, or none: a partial hand is not posed.
fn hand_bones(by_name: &std::collections::HashMap<&str, Entity>) -> Option<HandBones> {
    let mut joints = [[Entity::PLACEHOLDER; 15]; 2];
    for (side, slots) in ["l", "r"].into_iter().zip(joints.iter_mut()) {
        for (slot, name) in slots.iter_mut().zip(digit_joint_names(side)) {
            *slot = *by_name.get(name.as_str())?;
        }
    }
    Some(HandBones { joints })
}

/// A bone's rest rotation in the asset frame (its own and its parents' up to the scene root).
fn rest_in_asset(
    entity: Entity,
    scene: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&Transform>,
) -> Quat {
    let mut rotation = transforms
        .get(entity)
        .map_or(Quat::IDENTITY, |tf| tf.rotation);
    let mut current = parents.get(entity).ok().map(ChildOf::parent);
    while let Some(parent) = current.filter(|parent| *parent != scene) {
        if let Ok(tf) = transforms.get(parent) {
            rotation = tf.rotation * rotation;
        }
        current = parents.get(parent).ok().map(ChildOf::parent);
    }
    rotation
}

/// The bone's own axis, across its length, pointing where an arm bends at rest: the asset's back
/// (`humanoid_v2` is bound in an A-pose with the elbows behind, as the clip bake bends them).
fn elbow_pole(
    bone: Entity,
    scene: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&Transform>,
) -> Vec3 {
    let back = rest_in_asset(bone, scene, parents, transforms).inverse() * Vec3::NEG_Z;
    Vec3::new(back.x, 0.0, back.z).normalize_or_zero()
}

/// ART-015 component joints found in the scene, with their rest pose in the asset frame.
fn articulated_joints(
    by_name: &std::collections::HashMap<&str, Entity>,
    scene: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&Transform>,
) -> ArticulatedJoints {
    let mut joints = Vec::new();
    for name in ARTICULATED_JOINTS {
        let Some(&entity) = by_name.get(name) else {
            continue;
        };
        let Ok(rest) = transforms.get(entity) else {
            continue;
        };
        // Compose the parents' rest rotations up to the scene root (the asset frame).
        let mut parent_in_asset = Quat::IDENTITY;
        let mut current = parents.get(entity).ok().map(ChildOf::parent);
        while let Some(parent) = current.filter(|parent| *parent != scene) {
            if let Ok(tf) = transforms.get(parent) {
                parent_in_asset = tf.rotation * parent_in_asset;
            }
            current = parents.get(parent).ok().map(ChildOf::parent);
        }
        joints.push(ArticulatedJoint {
            name,
            entity,
            rest: *rest,
            parent_in_asset,
        });
    }
    ArticulatedJoints { joints }
}
