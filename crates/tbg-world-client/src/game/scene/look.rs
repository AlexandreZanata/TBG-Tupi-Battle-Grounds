//! Frontier look of the world camera: colour grade, sharpening and contact shade.

use bevy::{
    ecs::system::EntityCommands,
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};

use crate::game::settings::graphics::ContactShade;

const SHARPENING_STRENGTH: f32 = 0.35;

/// Every pass added here extends the frame by its encoding and submission, not by its
/// pixels. HDR with bloom cost a tenth of the frame rate for a glow that could not be seen
/// in daylight, so the camera stays on the in-shader tonemap.
pub(super) fn configure(camera: &mut EntityCommands) {
    camera.insert((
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
        // Restores the edge contrast that antialiasing softens.
        #[cfg(not(target_arch = "wasm32"))]
        bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening {
            enabled: true,
            sharpening_strength: SHARPENING_STRENGTH,
            denoise: false,
        },
        #[cfg(target_arch = "wasm32")]
        super::web_sharpening::WorldSharpening {
            strength: Vec4::new(SHARPENING_STRENGTH, 0.0, 0.0, 0.0),
        },
    ));
}

/// `temporal` is the native path whose depth, normal and history buffers can carry occlusion.
pub(super) fn contact_shade(camera: &mut EntityCommands, temporal: bool, shade: ContactShade) {
    camera.remove::<ScreenSpaceAmbientOcclusion>();
    // Compute-based occlusion relies on the temporal history to hide its sampling noise,
    // which lets two slices of two samples stand in for the costlier default on High.
    let quality_level = match shade {
        ContactShade::Off => return,
        ContactShade::Medium => ScreenSpaceAmbientOcclusionQualityLevel::Medium,
        ContactShade::High => ScreenSpaceAmbientOcclusionQualityLevel::High,
    };
    if temporal {
        camera.insert(ScreenSpaceAmbientOcclusion {
            quality_level,
            ..default()
        });
    }
}
