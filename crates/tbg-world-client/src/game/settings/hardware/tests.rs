//! Regression coverage for recommendation and antialiasing diagnostics on unusual renderers.

use super::*;

fn machine(kind: AdapterKind) -> HardwareGraphics {
    HardwareGraphics {
        adapter: Some(AdapterFacts {
            name: "fixture".into(),
            vendor_id: 0,
            device_id: 0,
            backend: "Vulkan".into(),
            driver: String::new(),
            driver_version: String::new(),
            kind,
            temporal_antialiasing: true,
            dedicated_memory_bytes: None,
            shared_memory_bytes: None,
        }),
        device: Some(DeviceFacts {
            max_texture_dimension_2d: 8192,
            max_buffer_size: 256 << 20,
            max_color_attachments: 8,
            timestamp_queries: true,
            texture_compression_bc: true,
        }),
        logical_threads: Some(12),
        system_memory_bytes: Some(16 << 30),
        display: DisplayFacts {
            viewport_pixels: Some([1920, 1080]),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn recommendation_respects_active_adapter_and_rendering_budget() {
    assert_eq!(HardwareGraphics::default().recommend(), None);
    let integrated = machine(AdapterKind::Integrated);
    assert_eq!(integrated.recommend().unwrap().preset, Detail::Medium);

    let mut discrete = machine(AdapterKind::Discrete);
    assert_eq!(discrete.recommend().unwrap().preset, Detail::High);
    discrete.display.viewport_pixels = Some([3840, 2160]);
    assert_eq!(discrete.recommend().unwrap().preset, Detail::Medium);
    discrete.logical_threads = Some(4);
    assert_eq!(discrete.recommend().unwrap().preset, Detail::Low);

    let virtual_gpu = machine(AdapterKind::Virtual);
    assert_eq!(
        virtual_gpu.recommend(),
        Some(Recommendation {
            preset: Detail::Low,
            reason: RecommendationReason::SoftwareOrVirtual,
        })
    );
}

#[test]
fn unavailable_temporal_path_reports_fxaa_without_replacing_selected_budgets() {
    let mut hardware = machine(AdapterKind::Discrete);
    hardware.adapter.as_mut().unwrap().temporal_antialiasing = false;
    let active = hardware.effective(Detail::ExtraHigh);
    assert_eq!(active.requested_antialiasing, Antialiasing::Temporal);
    assert_eq!(active.applied_antialiasing, Antialiasing::Fxaa);
    assert_eq!(
        active.antialiasing_fallback,
        Some(AntialiasingFallback::TemporalRequirementsUnavailable)
    );
    assert_eq!(active.configuration, Detail::ExtraHigh.configuration());
    assert_eq!(hardware.recommend().unwrap().preset, Detail::Low);
}
