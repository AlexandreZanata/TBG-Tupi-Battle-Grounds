//! Per-entity asset state: loading, socket resolution, animation, and fallback (AF01).

mod binding;
pub(super) mod material;
pub use material::{DisplacedSurface, InstanceSurfaces, SurfaceStyle};

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::gltf::Gltf;
use bevy::prelude::*;

use super::catalog::{AssetCatalog, Prepared};
use super::registry::AssetId;
use binding::{bind_scene, spawn_placeholder};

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
pub(crate) struct RequestedLod(pub usize);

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

#[derive(Component, Clone, Copy)]
pub struct AnimalChain {
    pub neck: Entity,
    pub head: Entity,
    pub tail: Entity,
    pub tail_mid: Option<Entity>,
    pub tail_tip: Option<Entity>,
    /// Hind left/right followed by fore left/right. The distal joint is the support marker.
    pub feet: [Option<[Entity; 3]>; 4],
}

/// The 15 digit joints of each hand of a `humanoid_v2` body (ART-004 0.2.0), left then right,
/// each in `thumb, index, middle, ring, pinky` order and proximal to distal.
#[derive(Component, Clone, Copy, Debug)]
pub struct HandBones {
    pub joints: [[Entity; 15]; 2],
}

/// The names of the digit joints in `HandBones` order for one side (`"l"` or `"r"`).
pub fn digit_joint_names(side: &str) -> impl Iterator<Item = String> + '_ {
    ["thumb", "index", "middle", "ring", "pinky"]
        .into_iter()
        .flat_map(move |digit| (1..=3).map(move |joint| format!("{digit}_{joint:02}_{side}")))
}

/// Articulated weapon components (ART-015), with each joint's rest pose captured at binding.
#[derive(Component, Clone, Debug, Default)]
pub struct ArticulatedJoints {
    pub joints: Vec<ArticulatedJoint>,
}

#[derive(Clone, Debug)]
pub struct ArticulatedJoint {
    /// The ART-015 joint name, such as `bow_string` or `flint_hammer`.
    pub name: &'static str,
    pub entity: Entity,
    pub rest: Transform,
    /// Rotation of the joint's parent frame relative to the asset root at rest, so motions
    /// authored in the asset frame can be applied in the joint's local frame.
    pub parent_in_asset: Quat,
}

/// ART-015 articulated joint names the client drives.
pub const ARTICULATED_JOINTS: [&str; 10] = [
    "bow_string",
    "bow_limb_upper",
    "bow_limb_lower",
    "bow_arrow",
    "crossbow_string",
    "crossbow_bolt",
    "flint_hammer",
    "flint_frizzen",
    "ramrod",
    "pistol_barrels",
];

/// Upper-body and limb bone entities resolved once after humanoid instancing
/// for multi-bone Aim Offset, Secondary Motion, Two-Bone Leg IK, and Off-Hand Weapon IK
/// (ADR-0028, MOTION03, MOTION04, MOTION06).
#[derive(Component, Clone, Copy, Debug)]
pub struct AimBones {
    pub pelvis: Entity,
    pub spine_01: Entity,
    pub spine_02: Entity,
    pub spine_03: Entity,
    pub clavicle_l: Entity,
    pub clavicle_r: Entity,
    pub neck: Entity,
    pub head: Entity,
    pub thigh_l: Entity,
    pub shin_l: Entity,
    pub foot_l: Entity,
    pub thigh_r: Entity,
    pub shin_r: Entity,
    pub foot_r: Entity,
    pub upperarm_l: Entity,
    pub forearm_l: Entity,
    pub hand_l: Entity,
    pub upperarm_r: Entity,
    pub forearm_r: Entity,
    pub hand_r: Entity,
    pub thigh_len: f32,
    pub shin_len: f32,
    pub upperarm_len: f32,
    pub forearm_len: f32,
    /// Each hand's rest rotation relative to its forearm (left, right).
    pub wrist_rest: [Quat; 2],
    /// Per arm (left, right), the upper arm's and the forearm's own axis that points where the
    /// elbow bends at rest (the asset's back): with it a solve keeps the elbow a hinge.
    pub arm_poles: [[Vec3; 2]; 2],
}

#[derive(Component)]
pub struct AnimationBinding {
    player: Entity,
    nodes: BTreeMap<String, AnimationNodeIndex>,
    current: Option<String>,
    managed_nodes: Vec<AnimationNodeIndex>,
}

impl AnimationBinding {
    pub(crate) fn managed_nodes(&self) -> impl Iterator<Item = AnimationNodeIndex> + '_ {
        self.managed_nodes.iter().copied()
    }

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

/// Optional local pose for gear carried away from its usual grip socket.
#[derive(Component, Clone, Copy)]
pub struct AttachmentPose(pub Transform);

#[derive(Component, Debug)]
pub struct AttachedTo {
    pub owner: Entity,
    pub socket: String,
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

pub(super) fn apply_animation_requests(
    mut roots: Query<
        (&mut AnimationBinding, &mut AnimationRequest),
        Or<(Changed<AnimationRequest>, Added<AnimationBinding>)>,
    >,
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
    attachments: Query<(
        Entity,
        &AttachedTo,
        Option<&ChildOf>,
        Option<&AttachmentPose>,
    )>,
    owners: Query<(&AssetInstance, Option<&ResolvedSockets>)>,
) {
    for (entity, attached, parent, pose) in &attachments {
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
            commands.entity(entity).insert((
                ChildOf(target),
                pose.map_or(Transform::IDENTITY, |p| p.0),
                visibility,
            ));
        }
    }
}

/// Swaps the LOD scene. Attachments move to the owner first so despawning the
/// old scene cannot take them along (ART-007-I05).
pub(super) fn apply_lod_requests(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut catalog: ResMut<AssetCatalog>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut instances: Query<(Entity, &mut AssetInstance, &RequestedLod, Option<&Children>)>,
    attachments: Query<(Entity, &AttachedTo)>,
    presentations: Query<(), With<Presentation>>,
) {
    for (entity, mut instance, requested, children) in &mut instances {
        if requested.0 != instance.lod
            && instance.state == InstanceState::Ready
            && matches!(
                catalog.prepare(
                    &instance.id,
                    requested.0,
                    &asset_server,
                    &gltfs,
                    &mut graphs
                ),
                Prepared::Pending
            )
        {
            // Continue presenting the old scene while the replacement GLB is transferred.
            continue;
        }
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
        commands.entity(entity).remove::<(
            AnimationBinding,
            ResolvedSockets,
            AimBones,
            AnimalChain,
            InstanceSurfaces,
        )>();
        instance.lod = requested.0;
        instance.state = InstanceState::Loading;
    }
}
