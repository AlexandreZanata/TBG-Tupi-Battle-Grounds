//! Asset registry plugin: one catalog, shared model handles, per-entity state (ART-011, AF01).
//!
//! Callers name assets by stable ID and never by file path:
//! [`spawn_asset`], [`play_animation`], [`attach_equipment`] and [`request_lod`].

mod blink;
mod catalog;
mod instance;
pub mod layers;
pub mod registry;
mod surfaces;

use bevy::prelude::*;

pub use catalog::{AssetCatalog, CatalogState};
pub use instance::{
    ARTICULATED_JOINTS, AimBones, AnimalChain, AnimationBinding, AnimationRequest,
    ArticulatedJoint, ArticulatedJoints, AssetInstance, AttachedTo, AttachmentPose,
    DisplacedSurface, FallbackReason, HandBones, InstanceState, InstanceSurfaces, ResolvedSockets,
    SurfaceStyle, digit_joint_names,
};
pub use registry::{AssetEntry, AssetId, AssetType, Registry, RegistryError};

/// The registry file inside the asset root; the client never lists directories.
pub const REGISTRY_PATH: &str = "registry.json";

/// Ordering sets exposed so gameplay systems can guarantee same-frame attachment binding.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AssetSystems {
    Pipeline,
    BindAttachments,
}

pub struct AssetRegistryPlugin;

impl Plugin for AssetRegistryPlugin {
    fn build(&self, app: &mut App) {
        surfaces::install(app);
        crate::appearance::install(app);
        app.init_asset::<catalog::RegistryAsset>()
            .add_systems(Update, (blink::bind, blink::animate).chain())
            .init_asset_loader::<catalog::RegistryLoader>()
            .add_systems(Startup, catalog::start_loading)
            .add_systems(
                Update,
                (
                    catalog::track_registry,
                    instance::apply_lod_requests,
                    instance::resolve_instances,
                    instance::material::apply,
                    instance::bind_attachments.in_set(AssetSystems::BindAttachments),
                    instance::apply_animation_requests,
                    catalog::release_unused_models,
                )
                    .chain()
                    .in_set(AssetSystems::Pipeline),
            );
    }
}

/// Spawns an instance of a registered asset. An unknown ID or a failed load
/// shows the built-in placeholder instead of another asset (ART-012-I06).
pub fn spawn_asset(commands: &mut Commands, id: AssetId, transform: Transform) -> Entity {
    commands
        .spawn((AssetInstance::new(id), transform, Visibility::default()))
        .id()
}

/// Requests a looping animation state from the asset's registry entry.
pub fn play_animation(commands: &mut Commands, entity: Entity, state: &str) {
    commands
        .entity(entity)
        .insert(AnimationRequest::looping(state));
}

/// Attaches another asset to a named socket of `owner`. The attachment is
/// re-bound after a LOD change and hidden while the socket is unavailable.
pub fn attach_equipment(
    commands: &mut Commands,
    owner: Entity,
    socket: &str,
    equipment: AssetId,
) -> Entity {
    let entity = spawn_asset(commands, equipment, Transform::IDENTITY);
    commands.entity(entity).insert(AttachedTo {
        owner,
        socket: socket.to_owned(),
    });
    entity
}

pub(crate) use instance::RequestedLod;

/// Switches the displayed LOD; attachments survive the swap (ART-007-I05).
pub fn request_lod(commands: &mut Commands, entity: Entity, lod: usize) {
    commands.entity(entity).insert(instance::RequestedLod(lod));
}
