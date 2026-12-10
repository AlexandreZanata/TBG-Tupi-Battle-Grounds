//! Saddles, riders, multi-weapon attachments, stride-synced layered riding, and multi-bone Aim Offset
//! (`ADR-0027`, `ADR-0028`, `ADR-0030`, `MOTION01-06`). Presentation only.

mod aim;
mod customize;
mod equip;
mod pose;
mod preview;
mod transition;

pub(super) use aim::aim_upper_body;
pub(super) use customize::{MountStyleTarget, customize};
pub(super) use equip::equip;
pub(super) use pose::pose;
pub(crate) use preview::{install_preview_pose, preview_pose};

use bevy::prelude::*;

/// The human's rest `socket_seat` relative to its feet (AF06 evidence).
pub(super) const SEAT: Vec3 = Vec3::new(-0.006, 0.835, -0.014);

/// A rider's rest seat: the canonical one, raised or lowered with a customized body's pelvis and
/// widened with its scale (ADR-0047 §3), so every body sits in the saddle and keeps its stirrups.
pub(super) fn seat_for(metrics: Option<&crate::appearance::BodyMetrics>) -> Vec3 {
    metrics.map_or(SEAT, |body| {
        Vec3::new(
            SEAT.x * body.scale,
            SEAT.y * body.pelvis_factor,
            SEAT.z * body.scale,
        )
    })
}

pub(super) fn seat_transform(offset: Vec3, rider_seat: Vec3, mount_scale: f32) -> Transform {
    Transform::from_translation((offset - rider_seat) / mount_scale)
        .with_scale(Vec3::splat(1.0 / mount_scale))
}

/// ADR-0047/0049: the launcher's young starter uses the live body's seated offset.
pub(crate) fn starter_seat(
    offset: Vec3,
    metrics: Option<&crate::appearance::BodyMetrics>,
) -> Transform {
    seat_transform(offset, seat_for(metrics), 1.0)
}

/// Maximum procedural aim pitch down/up (radians).
pub(super) const MIN_AIM_PITCH: f32 = -0.56;
pub(super) const MAX_AIM_PITCH: f32 = 0.42;

/// What one mount or on-foot rider avatar wears.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct Equipped {
    pub saddle: Option<Entity>,
    pub saddle_fit: Option<&'static str>,
    pub seat: Option<Entity>,
    pub rider_human: Option<Entity>,
    pub weapon: Option<Entity>,
    pub weapon_id: u8,
    pub appearance: usize,
    pub stowed: bool,
    /// ECO05: the body armor on `socket_saddle` and the public variant it shows.
    pub armor: Option<Entity>,
    pub armor_visual: u8,
    /// ADR-0057: procedural mount commercial cargo packs attached to `socket_saddle`.
    pub cargo: Option<Entity>,
    pub cargo_tier: u8,
    /// ADR-0047: the recipe the seated human wears now.
    pub look: Option<tbg_world_core::CharacterAppearance>,
    /// ADR-0056: the pieces the seated human wears now.
    pub attire: crate::appearance::Attire,
}

impl Equipped {
    /// Active weapon entity (either on the seated human or on-foot avatar).
    pub const fn active_weapon(self) -> Option<Entity> {
        self.weapon
    }
}

/// The anchor at `socket_rider`; its child is the seated human.
#[derive(Component)]
pub(super) struct Seat;

#[derive(Component, Default)]
pub(super) struct SeatedRider {
    pub(super) dismount: Option<f32>,

    pub(super) idle_time: f32,
}

/// Smoothly tracked procedural multi-bone upper-body Aim Offset applied post-animation (MOTION06).
#[derive(Component, Default)]
pub(super) struct AimTracker {
    pub active: bool,
    pub mounted: bool,
    pub target: Option<Vec3>,
    pub origin: Vec3,
    pub owner_yaw: f32,
    pub yaw: f32,
    pub pitch: f32,
}
