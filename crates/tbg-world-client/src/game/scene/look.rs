//! Frontier look of the world camera: HDR tone, colour grade, soft bloom, sharpening and contact shade.

use bevy::{
    anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening,
    camera::Hdr,
    ecs::system::EntityCommands,
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::bloom::Bloom,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};

/// `temporal` is the native path whose depth, normal and history buffers can carry occlusion.
pub(super) fn configure(camera: &mut EntityCommands, temporal: bool) {
    camera.insert((
        // Light stays linear until one shared tonemap, so bloom and the grade see true highlights.
        Hdr,
        ColorGrading {
            global: ColorGradingGlobal {
                post_saturation: 1.05,
                ..default()
            },
            midtones: ColorGradingSection {
                contrast: 1.04,
                ..default()
            },
            ..default()
        },
        // Energy-conserving scatter: sunlit thatch, water and fire glow without lifting the blacks.
        Bloom {
            intensity: 0.08,
            ..Bloom::NATURAL
        },
        // Restores the edge contrast that antialiasing and bloom soften, most visibly in motion.
        ContrastAdaptiveSharpening {
            enabled: true,
            sharpening_strength: 0.35,
            denoise: false,
        },
    ));
    if temporal {
        // Compute-based occlusion relies on the temporal history to hide its sampling noise,
        // which lets two slices of two samples stand in for the costlier default.
        camera.insert(ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium,
            ..default()
        });
    }
}
