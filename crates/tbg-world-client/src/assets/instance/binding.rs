//! Scene binding, bone-socket extraction, and placeholder fallback helpers (AF01).

use bevy::world_serialization::WorldInstanceReady;
use bevy::{gltf::GltfMaterialName, prelude::*};

use super::super::catalog::AssetCatalog;
use super::super::layers;
use super::{
    AimBones, AnimationBinding, AssetInstance, InstanceState, InstanceSurfaces, Presentation,
    ResolvedSockets,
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
    transforms: Query<&Transform>,
    materials: Query<(&MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>)>,
    mut instances: Query<&mut AssetInstance>,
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
    for entity in children.iter_descendants(scene) {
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
        });
    }
    commands.entity(root).insert(sockets);
    if customized {
        commands.entity(root).insert(surfaces);
    }
    instance.state = InstanceState::Ready;
}
