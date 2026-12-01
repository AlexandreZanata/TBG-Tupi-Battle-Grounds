//! Per-entity asset state: loading, scene binding, animation, sockets and fallback (AF01).

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::catalog::{AssetCatalog, Prepared};
use super::registry::AssetId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    RegistryUnavailable,
    UnknownAsset,
    MissingLod,
    LoadFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceState {
    Loading,
    Spawning,
    Ready,
    /// The built-in placeholder is shown; no other asset is ever substituted.
    Fallback(FallbackReason),
}

/// One displayed asset. Model data is shared; this state is per entity.
#[derive(Component, Debug)]
pub struct AssetInstance {
    pub id: AssetId,
    pub lod: usize,
    pub state: InstanceState,
}

impl AssetInstance {
    pub fn new(id: AssetId) -> Self {
        Self {
            id,
            lod: 0,
            state: InstanceState::Loading,
        }
    }
}

#[derive(Component)]
pub(super) struct RequestedLod(pub usize);

/// The child that holds the current LOD scene or the placeholder.
#[derive(Component)]
pub(super) struct Presentation;

/// Socket key to the scene entity that carries it, resolved after instancing.
#[derive(Component, Default, Debug)]
pub struct ResolvedSockets {
    pub entities: BTreeMap<String, Entity>,
    /// Registry sockets absent from the file; attachments to them stay hidden.
    pub missing: Vec<String>,
}

/// Spine bone entities resolved after instancing for procedural aim tracking (ADR-0028).
#[derive(Component, Clone, Copy, Debug)]
pub struct AimBones {
    pub spine_02: Entity,
    pub spine_03: Entity,
}

#[derive(Component)]
pub struct AnimationBinding {
    player: Entity,
    nodes: BTreeMap<String, AnimationNodeIndex>,
    current: Option<String>,
}

impl AnimationBinding {
    pub fn states(&self) -> impl Iterator<Item = &str> {
        self.nodes.keys().map(String::as_str)
    }

    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// The entity holding the scene's `AnimationPlayer`.
    pub fn player(&self) -> Entity {
        self.player
    }

    /// The graph node of a registry animation state.
    pub fn node(&self, state: &str) -> Option<AnimationNodeIndex> {
        self.nodes.get(state).copied()
    }
}

/// The animation state an entity should show. Outcomes stay server-owned;
/// this only selects presentation (C022-I03).
#[derive(Component, Clone, Debug)]
pub struct AnimationRequest {
    pub state: String,
    pub looped: bool,
    pub speed: f32,
    pub paused: bool,
    pub restart: bool,
}

impl AnimationRequest {
    pub fn looping(state: &str) -> Self {
        Self {
            state: state.to_owned(),
            looped: true,
            speed: 1.0,
            paused: false,
            restart: false,
        }
    }
}

#[derive(Component, Debug)]
pub struct AttachedTo {
    pub owner: Entity,
    pub socket: String,
}

/// Unlit magenta block: unmistakably a placeholder under any lighting.
fn spawn_placeholder(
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

pub(super) fn resolve_instances(
    mut commands: Commands,
    mut catalog: ResMut<AssetCatalog>,
    asset_server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut instances: Query<(Entity, &mut AssetInstance)>,
) {
    for (entity, mut instance) in &mut instances {
        if instance.state != InstanceState::Loading {
            continue;
        }
        match catalog.prepare(
            &instance.id,
            instance.lod,
            &asset_server,
            &gltfs,
            &mut graphs,
        ) {
            Prepared::Pending => {}
            Prepared::Scene(scene) => {
                commands
                    .spawn((Presentation, WorldAssetRoot(scene), ChildOf(entity)))
                    .observe(bind_scene);
                instance.state = InstanceState::Spawning;
            }
            Prepared::Unavailable(reason) => {
                warn!(
                    "asset {} is unavailable ({reason:?}); showing the placeholder",
                    instance.id
                );
                spawn_placeholder(&mut commands, entity, &mut meshes, &mut materials);
                instance.state = InstanceState::Fallback(reason);
            }
        }
    }
}

/// Runs once the scene exists: binds the animation graph and resolves sockets by name.
#[allow(clippy::too_many_arguments)]
fn bind_scene(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    catalog: Res<AssetCatalog>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    names: Query<&Name>,
    targets: Query<(&Name, &bevy::animation::AnimationTargetId)>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    players: Query<(), With<AnimationPlayer>>,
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
    let mut sockets = ResolvedSockets::default();
    for (key, node) in &entry.sockets {
        let found = children
            .iter_descendants(scene)
            .find(|entity| names.get(*entity).is_ok_and(|name| name.as_str() == node));
        match found {
            Some(entity) => {
                sockets.entities.insert(key.clone(), entity);
            }
            None => sockets.missing.push(key.clone()),
        }
    }
    let player = children
        .iter_descendants(scene)
        .find(|entity| players.contains(*entity));
    if let (Some(player), Some((graph, nodes))) =
        (player, catalog.graph(&instance.id, instance.lod))
    {
        if let Some(graph) = graphs.get_mut(graph) {
            let bones = children.iter_descendants(scene).filter_map(|entity| {
                targets
                    .get(entity)
                    .ok()
                    .map(|(name, target)| (name.as_str().to_owned(), *target))
            });
            super::layers::mask_strikes(graph.into_inner(), nodes, bones);
        }
        commands.entity(player).insert((
            AnimationGraphHandle(graph.clone()),
            AnimationTransitions::new(),
        ));
        commands.entity(root).insert(AnimationBinding {
            player,
            nodes: nodes.clone(),
            current: None,
        });
    }
    if let (Some(spine_02), Some(spine_03)) = (
        children.iter_descendants(scene).find(|entity| {
            names
                .get(*entity)
                .is_ok_and(|name| name.as_str() == "spine_02")
        }),
        children.iter_descendants(scene).find(|entity| {
            names
                .get(*entity)
                .is_ok_and(|name| name.as_str() == "spine_03")
        }),
    ) {
        commands
            .entity(root)
            .insert(AimBones { spine_02, spine_03 });
    }
    commands.entity(root).insert(sockets);
    instance.state = InstanceState::Ready;
}

pub(super) fn apply_animation_requests(
    mut roots: Query<(&mut AnimationBinding, &mut AnimationRequest)>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    for (mut binding, mut request) in &mut roots {
        let Ok((mut player, mut transitions)) = players.get_mut(binding.player) else {
            continue;
        };
        // An unknown state keeps the current clip; the registry is the only source of states.
        let Some(node) = binding.nodes.get(&request.state).copied() else {
            continue;
        };
        if binding.current.as_deref() != Some(request.state.as_str()) || request.restart {
            let blend = if binding.current.is_some() && !request.restart {
                150
            } else {
                0
            };
            let active = transitions.play(&mut player, node, Duration::from_millis(blend));
            if request.looped {
                active.repeat();
            }
            if request.restart {
                active.replay();
            }
            binding.current = Some(request.state.clone());
            request.restart = false;
        }
        if let Some(active) = player.animation_mut(node) {
            active.set_speed(request.speed);
            if request.paused {
                active.pause();
            } else {
                active.resume();
            }
        }
    }
}

/// Keeps each attachment parented to its socket; without one it waits hidden on the owner.
pub(super) fn bind_attachments(
    mut commands: Commands,
    attachments: Query<(Entity, &AttachedTo, Option<&ChildOf>)>,
    owners: Query<(&AssetInstance, Option<&ResolvedSockets>)>,
) {
    for (entity, attached, parent) in &attachments {
        let Ok((owner, sockets)) = owners.get(attached.owner) else {
            commands.entity(entity).despawn();
            continue;
        };
        let socket = sockets
            .filter(|_| owner.state == InstanceState::Ready)
            .and_then(|sockets| sockets.entities.get(&attached.socket).copied());
        let target = socket.unwrap_or(attached.owner);
        if parent.map(ChildOf::parent) != Some(target) {
            let visibility = if socket.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            commands
                .entity(entity)
                .insert((ChildOf(target), Transform::IDENTITY, visibility));
        }
    }
}

/// Swaps the LOD scene. Attachments move to the owner first so despawning the
/// old scene cannot take them along (ART-007-I05).
pub(super) fn apply_lod_requests(
    mut commands: Commands,
    mut instances: Query<(Entity, &mut AssetInstance, &RequestedLod, Option<&Children>)>,
    attachments: Query<(Entity, &AttachedTo)>,
    presentations: Query<(), With<Presentation>>,
) {
    for (entity, mut instance, requested, children) in &mut instances {
        commands.entity(entity).remove::<RequestedLod>();
        if requested.0 == instance.lod {
            continue;
        }
        for (attachment, attached) in &attachments {
            if attached.owner == entity {
                commands
                    .entity(attachment)
                    .insert((ChildOf(entity), Visibility::Hidden));
            }
        }
        for child in children.into_iter().flatten() {
            if presentations.contains(*child) {
                commands.entity(*child).despawn();
            }
        }
        commands
            .entity(entity)
            .remove::<(AnimationBinding, ResolvedSockets, AimBones)>();
        instance.lod = requested.0;
        instance.state = InstanceState::Loading;
    }
}
