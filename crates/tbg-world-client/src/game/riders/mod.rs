//! Saddles, riders, multi-weapon attachments, stride-synced layered riding, and multi-bone Aim Offset
//! (`ADR-0027`, `ADR-0028`, `ADR-0030`, `MOTION01-06`). Presentation only.

mod aim;
mod equip;
mod pose;

pub(super) use aim::aim_upper_body;
pub(super) use equip::equip;
pub(super) use pose::pose;

use bevy::prelude::*;

pub(super) const RIDER: &str = "human_base";
/// The human's rest `socket_seat` relative to its feet (AF06 evidence).
pub(super) const SEAT: Vec3 = Vec3::new(-0.006, 0.835, -0.014);
/// A climbing rider looks for its parked mount this close (m).
pub(super) const MOUNT_SEARCH_M: f32 = 4.0;
/// Maximum procedural upper-body aim twist left/right (radians, ~75 deg).
pub(super) const MAX_AIM_YAW: f32 = 1.31;
/// Maximum procedural aim pitch down/up (radians).
pub(super) const MIN_AIM_PITCH: f32 = -0.56;
pub(super) const MAX_AIM_PITCH: f32 = 0.42;
/// Upper-body masked layer weight matching `locomotion::LAYERED_WEIGHT`.
pub(super) const LAYERED_WEIGHT: f32 = 8.0;

/// What one mount or on-foot rider avatar wears.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct Equipped {
    pub saddle: Option<Entity>,
    pub seat: Option<Entity>,
    pub rider_human: Option<Entity>,
    pub weapon: Option<Entity>,
    pub weapon_id: u8,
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
    pub(super) shoot: Option<f32>,
    pub(super) reload: Option<f32>,
    pub(super) idle_time: f32,
    pub(super) last_shot_seq: u16,
}

/// Smoothly tracked procedural multi-bone upper-body Aim Offset applied post-animation (MOTION06).
#[derive(Component, Default)]
pub(super) struct AimTracker {
    pub active: bool,
    pub lod: super::secondary_motion::AnimLodTier,
    pub target: Option<Vec3>,
    pub origin: Vec3,
    pub owner_yaw: f32,
    pub yaw: f32,
    pub pitch: f32,
}
