//! Weapon presentation (ART-015): the `humanoid_v2` hand rig, per-weapon profiles and their
//! authoritative-phase timelines, articulated weapon components and the fingers of armed bodies.
//! Presentation only: nothing here creates, consumes or times a gameplay action.

mod components;
mod fingers;
pub(in crate::game) mod hands;
pub(in crate::game) mod profile;
pub(in crate::game) mod timeline;

pub(in crate::game) use components::drive_components;
pub(in crate::game) use fingers::pose_fingers;
