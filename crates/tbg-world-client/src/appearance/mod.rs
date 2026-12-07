//! Living identity runtime (ADR-0047): one parametric human family dressed per recipe.
//!
//! A look is applied in two steps. When its body scene is bound, [`rig::RigPose`] rewrites the
//! skeleton's rest translations and inverse binds ([`bind::LookRig`]); then [`dress`] bakes the
//! shape into shared mesh copies, swaps the skin material and binds the hair and beard modules
//! to the body's joints. Nothing here changes a collider, a hitbox or any gameplay value.
//! ADR-0056 adds worn pieces ([`wear::Attire`]): their modules bind like hair, take their dye
//! through [`wear_material`], and the body drops the triangles they hide.

pub mod bake;
pub mod bind;
pub mod cache;
pub mod catalog;
pub mod dress;
pub mod family;
pub mod material;
pub mod modules;
pub mod pelvis;
pub mod rig;
pub mod shape;
pub mod sidecar;
pub mod transit;
pub mod wear;
pub mod wear_material;

use bevy::app::AnimationSystems;
use bevy::pbr::MaterialPlugin;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use tbg_world_core::CharacterAppearance;

pub use family::{BODY_ASSET, IdentityFamily};
pub use material::SkinMaterial;
pub use transit::{SkinTransitMaterial, WearTransitMaterial};
pub use wear::Attire;
pub use wear_material::WearMaterial;

/// The recipe an explorer entity wears. Insert it with the `identity_human` asset instance; the
/// binding and dressing systems read it, and a change re-dresses the body.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearanceLook(pub CharacterAppearance);

/// Presentation measurements of a dressed body, for cameras, seats and grips. Never read by
/// collision, hit or movement code (ADR-0047 §7).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct BodyMetrics {
    /// Uniform skeleton scale relative to the canonical 1.75 m body.
    pub scale: f32,
    /// Thigh and shin length factor.
    pub leg_ratio: f32,
    /// Standing pelvis height over the canonical one; scales clip pelvis motion and the seat.
    pub pelvis_factor: f32,
    pub height_m: f32,
    /// Trunk width over the canonical body's at the waist, before `scale`; set once the body is
    /// dressed. Widens clearance volumes and hip carries.
    pub girth: f32,
}

impl Default for BodyMetrics {
    fn default() -> Self {
        Self {
            scale: 1.0,
            leg_ratio: 1.0,
            pelvis_factor: 1.0,
            height_m: 1.75,
            girth: 1.0,
        }
    }
}

/// `Update` set for parametric identity dressing so world spawns/despawns settle first.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppearanceUpdateSystems;

/// `PostUpdate` set that adapts sampled clips to the body, between animation and the pose chain.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppearanceSystems;

pub(crate) fn install(app: &mut App) {
    app.init_asset::<sidecar::Sidecar>()
        .register_asset_loader(sidecar::SidecarLoader)
        .add_plugins(MaterialPlugin::<SkinMaterial>::default())
        .add_plugins(MaterialPlugin::<WearMaterial>::default())
        .init_resource::<cache::LookCache>()
        .add_systems(Startup, family::load)
        .add_systems(
            Update,
            (
                family::stack_layers,
                dress::redress_on_change,
                dress::dress_bodies,
                modules::dress_modules,
                cache::evict,
            )
                .chain()
                .in_set(AppearanceUpdateSystems),
        )
        .configure_sets(
            PostUpdate,
            AppearanceSystems
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        )
        .add_systems(PostUpdate, pelvis::scale_pelvis.in_set(AppearanceSystems));
}
