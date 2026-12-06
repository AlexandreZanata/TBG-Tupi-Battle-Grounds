//! Shared desktop client and the offline asset inspection tools.

pub mod appearance;
pub mod asset_lab;
pub mod assets;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod desktop_update;
pub(crate) mod diagnostics;
pub mod display;
pub(crate) mod frontier_ui;
pub mod game;
#[cfg(not(target_arch = "wasm32"))]
pub mod io_pool;
#[cfg(not(target_arch = "wasm32"))]
pub mod launcher;
pub mod menu_scene;
pub mod photo;
pub mod profile;
#[cfg(not(target_arch = "wasm32"))]
pub mod schedule_executor;
#[cfg(all(feature = "system-trace", not(target_arch = "wasm32")))]
pub mod system_trace;

pub mod prototype;
pub(crate) mod scenery;
