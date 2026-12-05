//! Selects the world camera's antialiasing from the profile's budget and the actual renderer.

use bevy::{
    anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing},
    core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass},
    ecs::system::EntityCommands,
    light::ShadowFilteringMethod,
    prelude::*,
    render::camera::{MipBias, TemporalJitter},
};

use crate::game::settings::graphics::Antialiasing;

/// Returns whether the temporal path, with its depth and motion-vector history, is active.
pub(super) fn configure(
    camera: &mut EntityCommands,
    wanted: Antialiasing,
    temporal_supported: bool,
) -> bool {
    // Gaussian PCF is stable without relying on history, even on the frame of a cut.
    camera.insert((Msaa::Off, ShadowFilteringMethod::Gaussian));
    if wanted == Antialiasing::Temporal && temporal_supported {
        // The official component requires the Halton jitter, depth and velocity passes.
        // Keep the true pixel footprint for existing and authored mip chains.
        camera.insert((TemporalAntiAliasing::default(), MipBias(0.0)));
        info!("World camera uses TAA with depth and motion vectors");
        true
    } else {
        camera.insert(Fxaa::default());
        // A depth-only prepass lets the main pass shade each pixel about once instead of
        // every overlapping leaf and wall: on Intel UHD at Low it halves the opaque fragments.
        #[cfg(not(target_arch = "wasm32"))]
        camera.insert(DepthPrepass);
        info!("World camera uses FXAA");
        false
    }
}

/// Drops both antialiasing paths and the prepasses only they and contact shade request, so a
/// profile change leaves no pass of the previous one running.
pub(super) fn clear(camera: &mut EntityCommands) {
    camera.remove::<(
        TemporalAntiAliasing,
        TemporalJitter,
        MipBias,
        Fxaa,
        DepthPrepass,
        NormalPrepass,
        MotionVectorPrepass,
    )>();
}
