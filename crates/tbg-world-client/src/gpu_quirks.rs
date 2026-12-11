//! Renderer workarounds for graphics drivers with known faults, chosen once the adapter is known.
//!
//! Intel's drivers for its integrated GPUs have hung while drawing this game. On Windows, Intel
//! support article 000102979 ("Simple WebGPU application Hangs with Indirect Draw Calls on UHD 700
//! and Iris Xe iGPUs") documents a hang on indirect draw calls; Bevy draws every mesh batch
//! indirectly when the adapter supports GPU culling, and it quits on a lost device, so on those
//! laptops the game froze and then closed. On Linux a 0.9.4.2 player report on an Iris Xe (Tiger
//! Lake, Mesa) hangs about nine seconds after entering the world at every graphics profile
//! (i915 error code `12:1:85dffdfb`). That class of hang reproduces on this project's Intel iGPU
//! from the terrain fragment alone, with or without this path (`game/terrain.rs` handles it).
//! This path covers the indirect-draw fault and keeps GPU light clustering off the same drivers.
//!
//! On an Intel integrated GPU, every camera therefore draws its mesh batches directly (mesh data
//! is still built on the GPU and culling stays on the CPU) and lights are clustered by the CPU,
//! the upstream fallback when GPU clustering is unsupported: the same visible scene through
//! supported paths (C022-I01). `TBG_ORIGINS_GPU_SAFE=on|off` overrides the choice on any machine.

use bevy::{
    light::cluster::GlobalClusterSettings,
    prelude::*,
    render::{
        RenderPlugin,
        renderer::RenderAdapterInfo,
        settings::{RenderCreation, WgpuFeatures},
        view::NoIndirectDrawing,
    },
};

/// Renderer policy applied before Bevy opens the native device.
pub fn render_plugin() -> RenderPlugin {
    let mut plugin = RenderPlugin::default();
    if cfg!(target_os = "linux")
        && let RenderCreation::Automatic(settings) = &mut plugin.render_creation
    {
        // Lavapipe can list matrix configurations while rejecting the feature at device creation.
        // Origins does not use cooperative matrices.
        settings
            .disabled_features
            .get_or_insert_with(WgpuFeatures::empty)
            .insert(WgpuFeatures::EXPERIMENTAL_COOPERATIVE_MATRIX);
    }
    plugin
}

/// Environment override: `on` or `off`; anything else leaves the choice to the adapter.
pub const GPU_SAFE_ENV: &str = "TBG_ORIGINS_GPU_SAFE";

/// PCI vendor id of Intel.
const INTEL: u32 = 0x8086;

/// Whether the driver-fault workarounds apply, and why when they do.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuSafeMode {
    Kept,
    Safe(Reason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Intel integrated graphics (Intel article 000102979 on Windows, hangs on Linux too).
    IntelIntegrated,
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
pub fn gpu_safe_mode(adapter: Adapter, requested: Option<&str>) -> GpuSafeMode {
    match requested
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("on") => return GpuSafeMode::Safe(Reason::Requested),
        Some("off") => return GpuSafeMode::Kept,
        _ => {}
    }
    if adapter.integrated && adapter.vendor == INTEL {
        GpuSafeMode::Safe(Reason::IntelIntegrated)
    } else {
        GpuSafeMode::Kept
    }
}

/// Add after `DefaultPlugins` to every native app that renders a 3D scene.
pub struct Plugin;

impl bevy::app::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        app.add_observer(mark_new_camera)
            .add_systems(PreStartup, mark_existing_cameras);
    }

    /// `RenderPlugin::finish` and `PbrPlugin::finish` ran first (they are added earlier), so the
    /// adapter and the cluster settings are known here.
    fn finish(&self, app: &mut App) {
        let Some(info) = app.world().get_resource::<RenderAdapterInfo>() else {
            return;
        };
        let adapter = Adapter::of(info);
        let requested = std::env::var(GPU_SAFE_ENV).ok();
        let choice = gpu_safe_mode(adapter, requested.as_deref());
        if let GpuSafeMode::Safe(reason) = choice {
            info!("GPU safe mode ({reason:?}): direct mesh draws and CPU light clustering");
            disable_gpu_clustering(app.world_mut());
        }
        app.insert_resource(choice);
    }
}

/// Clusters lights on the CPU, the upstream fallback, so the GPU records no clustering raster or
/// compute passes. The rest of the cluster settings (storage buffers, decals, limits) stay.
fn disable_gpu_clustering(world: &mut World) {
    let Some(mut settings) = world.get_resource_mut::<GlobalClusterSettings>() else {
        return;
    };
    settings.gpu_clustering = None;
}

fn mark_new_camera(add: On<Add<Camera>>, choice: Option<Res<GpuSafeMode>>, mut commands: Commands) {
    if choice.is_some_and(|choice| *choice != GpuSafeMode::Kept) {
        commands.entity(add.entity).insert(NoIndirectDrawing);
    }
}

/// Cameras spawned before the observer existed.
fn mark_existing_cameras(
    choice: Option<Res<GpuSafeMode>>,
    cameras: Query<Entity, (With<Camera>, Without<NoIndirectDrawing>)>,
    mut commands: Commands,
) {
    if choice.is_some_and(|choice| *choice != GpuSafeMode::Kept) {
        for camera in &cameras {
            commands.entity(camera).insert(NoIndirectDrawing);
        }
    }
}

#[cfg(test)]
mod tests;
