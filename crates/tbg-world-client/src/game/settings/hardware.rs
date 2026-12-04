//! Collects native renderer capabilities and suggests a graphics preset without changing it.

use bevy::{
    prelude::*,
    render::{
        render_resource::WgpuFeatures,
        renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice},
    },
    window::{Monitor, OnMonitor, PrimaryMonitor, PrimaryWindow},
};
use serde::Serialize;

use super::graphics::{Detail, GraphicsConfiguration};

mod platform;

#[cfg(not(target_arch = "wasm32"))]
use bevy::{
    render::{renderer::RenderInstance, settings::Backends},
    tasks::{IoTaskPool, Task, block_on, poll_once},
};

pub struct HardwareGraphicsPlugin;

impl Plugin for HardwareGraphicsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HardwareGraphics>()
            .add_systems(Startup, inspect_adapter)
            .add_systems(Update, refresh_display);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(PostStartup, probe_discrete_alternative)
            .add_systems(Update, finish_probe.run_if(resource_exists::<AdapterProbe>));
    }
}

#[derive(Debug, Clone, Default, Resource, Serialize)]
pub struct HardwareGraphics {
    pub adapter: Option<AdapterFacts>,
    pub device: Option<DeviceFacts>,
    pub display: DisplayFacts,
    pub logical_threads: Option<usize>,
    pub physical_cores: Option<usize>,
    pub system_memory_bytes: Option<u64>,
    pub discrete_alternative: Option<String>,
    pub recommendation: Option<Recommendation>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdapterFacts {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub backend: String,
    pub driver: String,
    pub driver_version: String,
    pub kind: AdapterKind,
    pub temporal_antialiasing: bool,
    // wgpu does not expose a portable adapter memory budget. Leave unknown facts explicit.
    pub dedicated_memory_bytes: Option<u64>,
    pub shared_memory_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AdapterKind {
    Integrated,
    Discrete,
    Virtual,
    Software,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct DeviceFacts {
    pub max_texture_dimension_2d: u32,
    pub max_buffer_size: u64,
    pub max_color_attachments: u32,
    pub timestamp_queries: bool,
    pub texture_compression_bc: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct DisplayFacts {
    pub viewport_pixels: Option<[u32; 2]>,
    pub monitor_pixels: Option<[u32; 2]>,
    pub refresh_millihertz: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Recommendation {
    pub preset: Detail,
    pub reason: RecommendationReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum RecommendationReason {
    SoftwareOrVirtual,
    Constrained,
    Integrated,
    Discrete,
    KnownRenderer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Antialiasing {
    Temporal,
    Fxaa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AntialiasingFallback {
    AdapterUnavailable,
    TemporalRequirementsUnavailable,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct AppliedGraphics {
    pub preset: Detail,
    pub configuration: GraphicsConfiguration,
    pub requested_antialiasing: Antialiasing,
    pub applied_antialiasing: Antialiasing,
    pub antialiasing_fallback: Option<AntialiasingFallback>,
}

impl HardwareGraphics {
    pub fn effective(&self, preset: Detail) -> AppliedGraphics {
        let antialiasing_fallback = match self.adapter.as_ref() {
            Some(adapter) if adapter.temporal_antialiasing => None,
            Some(_) => Some(AntialiasingFallback::TemporalRequirementsUnavailable),
            None => Some(AntialiasingFallback::AdapterUnavailable),
        };
        AppliedGraphics {
            preset,
            configuration: preset.configuration(),
            requested_antialiasing: Antialiasing::Temporal,
            applied_antialiasing: if antialiasing_fallback.is_none() {
                Antialiasing::Temporal
            } else {
                Antialiasing::Fxaa
            },
            antialiasing_fallback,
        }
    }

    fn recommend(&self) -> Option<Recommendation> {
        let adapter = self.adapter.as_ref()?;
        let viewport_fits = self.display.viewport_pixels.is_some_and(|[width, height]| {
            u64::from(width) * u64::from(height) <= 2560 * 1440 && width > 0 && height > 0
        });
        let weak_cpu = self.logical_threads.is_some_and(|threads| threads < 6);
        let limited_memory = self
            .system_memory_bytes
            .is_some_and(|bytes| bytes < 6 << 30);
        let low_device_limits = self
            .device
            .is_some_and(|device| device.max_texture_dimension_2d < 4096);
        let desktop_headroom = self.logical_threads.is_some_and(|threads| threads >= 8)
            && viewport_fits
            && self
                .device
                .is_some_and(|device| device.max_texture_dimension_2d >= 8192);
        let (preset, reason) = match adapter.kind {
            AdapterKind::Software | AdapterKind::Virtual => {
                (Detail::Low, RecommendationReason::SoftwareOrVirtual)
            }
            _ if weak_cpu
                || limited_memory
                || low_device_limits
                || !adapter.temporal_antialiasing =>
            {
                (Detail::Low, RecommendationReason::Constrained)
            }
            AdapterKind::Integrated => (Detail::Medium, RecommendationReason::Integrated),
            AdapterKind::Discrete if desktop_headroom => {
                (Detail::High, RecommendationReason::Discrete)
            }
            _ => (Detail::Medium, RecommendationReason::KnownRenderer),
        };
        Some(Recommendation { preset, reason })
    }
}

pub(crate) fn supports_temporal(adapter: Option<&RenderAdapter>) -> bool {
    !cfg!(target_arch = "wasm32")
        && adapter.is_some_and(|a| a.get_downlevel_capabilities().is_webgpu_compliant())
}

fn inspect_adapter(
    adapter: Option<Res<RenderAdapter>>,
    info: Option<Res<RenderAdapterInfo>>,
    device: Option<Res<RenderDevice>>,
    mut hardware: ResMut<HardwareGraphics>,
) {
    hardware.adapter = info.map(|info| AdapterFacts {
        name: info.name.clone(),
        vendor_id: info.vendor,
        device_id: info.device,
        backend: format!("{:?}", info.backend),
        driver: info.driver.clone(),
        driver_version: info.driver_info.clone(),
        kind: adapter_kind(&format!("{:?}", info.device_type)),
        temporal_antialiasing: supports_temporal(adapter.as_deref()),
        dedicated_memory_bytes: None,
        shared_memory_bytes: None,
    });
    hardware.device = device.map(|device| {
        let features = device.features();
        let limits = device.limits();
        DeviceFacts {
            max_texture_dimension_2d: limits.max_texture_dimension_2d,
            max_buffer_size: limits.max_buffer_size,
            max_color_attachments: limits.max_color_attachments,
            timestamp_queries: features.contains(WgpuFeatures::TIMESTAMP_QUERY),
            texture_compression_bc: features.contains(WgpuFeatures::TEXTURE_COMPRESSION_BC),
        }
    });
    hardware.logical_threads = std::thread::available_parallelism().ok().map(usize::from);
    hardware.physical_cores = platform::physical_cores();
    hardware.system_memory_bytes = platform::system_memory_bytes();
    hardware.recommendation = hardware.recommend();
}

// Bevy exposes AdapterInfo but does not re-export its DeviceType enum. Keep its diagnostic
// spelling out of the public report categories and handle unrecognized variants conservatively.
fn adapter_kind(wgpu_description: &str) -> AdapterKind {
    match wgpu_description {
        "IntegratedGpu" => AdapterKind::Integrated,
        "DiscreteGpu" => AdapterKind::Discrete,
        "VirtualGpu" => AdapterKind::Virtual,
        "Cpu" => AdapterKind::Software,
        _ => AdapterKind::Unknown,
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
struct AdapterProbe(Task<Option<String>>);

#[cfg(not(target_arch = "wasm32"))]
fn probe_discrete_alternative(
    mut commands: Commands,
    hardware: Res<HardwareGraphics>,
    instance: Option<Res<RenderInstance>>,
) {
    let Some(instance) = instance else { return };
    if hardware.adapter.as_ref().map(|gpu| gpu.kind) != Some(AdapterKind::Integrated) {
        return;
    }
    let instance = instance.as_ref().clone();
    commands.insert_resource(AdapterProbe(IoTaskPool::get().spawn(async move {
        instance
            .enumerate_adapters(Backends::all())
            .await
            .iter()
            .map(|adapter| adapter.get_info())
            .find(|info| adapter_kind(&format!("{:?}", info.device_type)) == AdapterKind::Discrete)
            .map(|info| info.name)
    })));
}

#[cfg(not(target_arch = "wasm32"))]
fn finish_probe(
    mut commands: Commands,
    mut probe: ResMut<AdapterProbe>,
    mut hardware: ResMut<HardwareGraphics>,
) {
    if let Some(alternative) = block_on(poll_once(&mut probe.0)) {
        hardware.discrete_alternative = alternative;
        commands.remove_resource::<AdapterProbe>();
    }
}

fn refresh_display(
    windows: Query<(&Window, Option<&OnMonitor>), With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    primary: Query<&Monitor, With<PrimaryMonitor>>,
    mut hardware: ResMut<HardwareGraphics>,
) {
    let Ok((window, on_monitor)) = windows.single() else {
        return;
    };
    let monitor = on_monitor
        .and_then(|monitor| monitors.get(monitor.0).ok())
        .or_else(|| primary.single().ok());
    let display = DisplayFacts {
        viewport_pixels: Some([window.physical_width(), window.physical_height()]),
        monitor_pixels: monitor.map(|m| [m.physical_width, m.physical_height]),
        refresh_millihertz: monitor.and_then(|m| m.refresh_rate_millihertz),
    };
    if hardware.display != display {
        hardware.display = display;
        hardware.recommendation = hardware.recommend();
    }
}

#[cfg(test)]
mod tests;
