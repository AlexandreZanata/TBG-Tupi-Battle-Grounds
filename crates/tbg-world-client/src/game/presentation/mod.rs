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

/// Pose authoring reads a presentation file from `TBG_PRESENTATION_DIR` instead of the bundled
/// copy, so a Pose Lab iteration needs no rebuild. Desktop only; shipped builds never set it.
pub(in crate::game) fn authoring_override(name: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dir = std::env::var_os("TBG_PRESENTATION_DIR")?;
        let path = std::path::Path::new(&dir).join(name);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                bevy::log::warn!("presentation authoring override: {}", path.display());
                return Some(text);
            }
            Err(error) => bevy::log::warn!("{}: {error}", path.display()),
        }
    }
    let _ = name;
    None
}
