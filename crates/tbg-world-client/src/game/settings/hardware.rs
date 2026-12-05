//! Recognizes the renderer and the machine at launch and, while the player leaves graphics on
//! automatic, picks the profile this hardware can carry.
//!
//! Only presentation follows the choice: the world, collision and every authoritative outcome
//! are identical on every profile.

use bevy::{
    prelude::*,
    render::renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice},
    window::PrimaryWindow,
};

use super::{SettingsState, quality::Detail};

mod platform;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum AdapterKind {
    Integrated,
    Discrete,
    Virtual,
    Software,
    Unknown,
}

/// The facts the automatic profile depends on.
#[derive(Debug, Clone)]
pub(crate) struct Machine {
    pub name: String,
    pub kind: AdapterKind,
    /// Whether the renderer supports the temporal path (TAA and its prepasses).
    pub temporal: bool,
    pub max_texture: u32,
    pub threads: Option<usize>,
    pub memory_bytes: Option<u64>,
    pub viewport: UVec2,
}

const GIB: u64 = 1 << 30;

impl Machine {
    pub(crate) fn recommend(&self) -> Detail {
        // Integrated GPUs share this memory, and a 4-thread CPU is busy before it renders.
        let weak_cpu = self.threads.is_some_and(|threads| threads < 6);
        let low_memory = self.memory_bytes.is_some_and(|bytes| bytes < 7 * GIB);
        let limited = weak_cpu || low_memory || !self.temporal || self.max_texture < 4096;
        match self.kind {
            AdapterKind::Software | AdapterKind::Virtual => Detail::Low,
            _ if limited => Detail::Low,
            AdapterKind::Integrated if strong_integrated(&self.name) => Detail::Medium,
            AdapterKind::Integrated => Detail::Low,
            AdapterKind::Discrete if self.headroom() => Detail::Ultra,
            AdapterKind::Discrete if self.threads.is_none_or(|threads| threads >= 8) => {
                Detail::High
            }
            AdapterKind::Discrete | AdapterKind::Unknown => Detail::Medium,
        }
    }

    /// A many-core machine with ample memory driving at most a 1440p window. The frame-rate
    /// check in `calibrate` still steps Ultra down when the GPU cannot keep the display's pace.
    fn headroom(&self) -> bool {
        self.threads.is_some_and(|threads| threads >= 12)
            && self.memory_bytes.is_some_and(|bytes| bytes >= 15 * GIB)
            && self.max_texture >= 16384
            && self.viewport.x.saturating_mul(self.viewport.y) <= 2560 * 1440
    }
}

/// Integrated GPUs with enough execution units for Medium; older and smaller ones start Low.
/// Unlisted names start Low, the safe side: the player can still raise the profile.
fn strong_integrated(name: &str) -> bool {
    const KNOWN: [&str; 10] = [
        "iris(r) xe",
        "iris xe",
        "arc(",
        "radeon 680m",
        "radeon 760m",
        "radeon 780m",
        "radeon 880m",
        "radeon 890m",
        "radeon 8060s",
        "apple m",
    ];
    let name = name.to_ascii_lowercase();
    KNOWN.iter().any(|known| name.contains(known))
}

pub(crate) fn supports_temporal(adapter: Option<&RenderAdapter>) -> bool {
    !cfg!(target_arch = "wasm32")
        && adapter.is_some_and(|a| a.get_downlevel_capabilities().is_webgpu_compliant())
}

// Bevy does not re-export wgpu's DeviceType; unrecognized variants stay conservative.
fn adapter_kind(wgpu_description: &str) -> AdapterKind {
    match wgpu_description {
        "IntegratedGpu" => AdapterKind::Integrated,
        "DiscreteGpu" => AdapterKind::Discrete,
        "VirtualGpu" => AdapterKind::Virtual,
        "Cpu" => AdapterKind::Software,
        _ => AdapterKind::Unknown,
    }
}

/// Runs once the renderer exists and before the world camera is built, so the first frame
/// already uses the automatic profile.
pub(in crate::game) fn resolve(
    info: Option<Res<RenderAdapterInfo>>,
    adapter: Option<Res<RenderAdapter>>,
    device: Option<Res<RenderDevice>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut settings: ResMut<SettingsState>,
) {
    let (Some(info), Some(device)) = (info, device) else {
        return;
    };
    let machine = Machine {
        name: info.name.clone(),
        kind: adapter_kind(&format!("{:?}", info.device_type)),
        temporal: supports_temporal(adapter.as_deref()),
        max_texture: device.limits().max_texture_dimension_2d,
        threads: std::thread::available_parallelism().ok().map(usize::from),
        memory_bytes: platform::system_memory_bytes(),
        viewport: windows
            .single()
            .map_or(UVec2::ZERO, |window| window.physical_size()),
    };
    // The browser build keeps its single presentation until the web phase reopens.
    let recommended = if cfg!(target_arch = "wasm32") {
        Detail::High
    } else {
        machine.recommend()
    };
    info!(
        "Graphics hardware: {} {:?}, {:?} threads ({:?} cores), {:?} MiB, suggests {:?}",
        machine.name,
        machine.kind,
        machine.threads,
        platform::physical_cores(),
        machine.memory_bytes.map(|bytes| bytes >> 20),
        recommended,
    );
    settings.recommended_detail = recommended;
    if settings.follows_hardware() && settings.auto_adapter != machine.name {
        settings.detail = recommended;
        settings.auto_adapter = machine.name;
        super::storage::save(&settings);
    }
}
