//! Shared desktop client and the offline asset inspection tools.

pub mod asset_lab;
pub mod assets;
pub mod game;
#[cfg(not(target_arch = "wasm32"))]
pub mod launcher;

pub mod prototype;
