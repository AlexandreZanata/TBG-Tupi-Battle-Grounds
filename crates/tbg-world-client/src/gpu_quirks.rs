//! Renderer workarounds for graphics drivers with known faults, chosen once the adapter is known.
//!
//! Intel's Windows driver for its integrated GPUs (UHD 700 series and Iris Xe among them) hangs on
//! indirect draw calls and then removes the device (Intel support article 000102979, "Simple
//! WebGPU application Hangs with Indirect Draw Calls on UHD 700 and Iris Xe iGPUs", still open).
//! Bevy draws every mesh batch indirectly when the adapter supports GPU culling, and it quits on a
//! lost device, so on those laptops the game froze and then closed. There, every camera draws its
//! batches directly instead: mesh data is still built on the GPU, culling stays on the CPU, and
//! the frame shows the same scene (C022-I01, a platform adapter that keeps the visible result).
//!
//! `TBG_ORIGINS_INDIRECT_DRAWS=off` applies the same path on any machine (QA, support), and `on`
//! keeps indirect draws even where the workaround would apply.

use bevy::{
    prelude::*,
    render::{renderer::RenderAdapterInfo, view::NoIndirectDrawing},
};

/// Environment override: `off` or `on`; anything else leaves the choice to the adapter.
pub const INDIRECT_DRAWS_ENV: &str = "TBG_ORIGINS_INDIRECT_DRAWS";

/// PCI vendor id of Intel.
const INTEL: u32 = 0x8086;

/// Whether cameras draw mesh batches indirectly, and why not when they don't.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndirectDraws {
    Kept,
    Off(Reason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Intel integrated graphics under Windows (Intel article 000102979).
    IntelIntegratedOnWindows,
    /// The environment override asked for it.
    Requested,
}

/// The facts the choice depends on, read from the adapter the renderer picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    pub vendor: u32,
    pub integrated: bool,
}

impl Adapter {
    fn of(info: &RenderAdapterInfo) -> Self {
        // Bevy does not re-export wgpu's `DeviceType`, so its name is compared.
        Self {
            vendor: info.vendor,
            integrated: format!("{:?}", info.device_type) == "IntegratedGpu",
        }
    }
}

/// Pure choice: the override first, then the driver fault list.
pub fn indirect_draws(adapter: Adapter, windows: bool, requested: Option<&str>) -> IndirectDraws {
    match requested
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("off") => return IndirectDraws::Off(Reason::Requested),
        Some("on") => return IndirectDraws::Kept,
        _ => {}
    }
    if windows && adapter.integrated && adapter.vendor == INTEL {
        IndirectDraws::Off(Reason::IntelIntegratedOnWindows)
    } else {
        IndirectDraws::Kept
    }
}

/// Add after `DefaultPlugins` to every native app that renders a 3D scene.
pub struct Plugin;

impl bevy::app::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        app.add_observer(mark_new_camera)
            .add_systems(PreStartup, mark_existing_cameras);
    }

    /// `RenderPlugin::finish` ran first (it is added earlier), so the adapter is known here.
    fn finish(&self, app: &mut App) {
        let Some(info) = app.world().get_resource::<RenderAdapterInfo>() else {
            return;
        };
        let requested = std::env::var(INDIRECT_DRAWS_ENV).ok();
        let choice = indirect_draws(
            Adapter::of(info),
            cfg!(target_os = "windows"),
            requested.as_deref(),
        );
        if let IndirectDraws::Off(reason) = choice {
            info!("Indirect draws off ({reason:?}): each camera draws its mesh batches directly");
        }
        app.insert_resource(choice);
    }
}

fn mark_new_camera(
    add: On<Add<Camera>>,
    choice: Option<Res<IndirectDraws>>,
    mut commands: Commands,
) {
    if choice.is_some_and(|choice| *choice != IndirectDraws::Kept) {
        commands.entity(add.entity).insert(NoIndirectDrawing);
    }
}

/// Cameras spawned before the observer existed.
fn mark_existing_cameras(
    choice: Option<Res<IndirectDraws>>,
    cameras: Query<Entity, (With<Camera>, Without<NoIndirectDrawing>)>,
    mut commands: Commands,
) {
    if choice.is_some_and(|choice| *choice != IndirectDraws::Kept) {
        for camera in &cameras {
            commands.entity(camera).insert(NoIndirectDrawing);
        }
    }
}

#[cfg(test)]
mod tests;
