//! Chronicles on the field HUD (`ADR-0067` §7): the tracked-quest card beside the minimap, the
//! notice toasts and the interface cues they ask the audio driver for.

mod toasts;
mod tracker;

pub(in crate::game) use toasts::{
    ChronicleCues, needed as toasts_needed, setup as setup_toasts, update as update_toasts,
};
pub(in crate::game) use tracker::{
    needed as tracker_needed, setup as setup_tracker, update as update_tracker,
};
