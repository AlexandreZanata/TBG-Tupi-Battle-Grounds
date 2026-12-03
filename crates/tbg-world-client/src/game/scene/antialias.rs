//! Selects native-resolution world-camera antialiasing from the actual renderer.

use bevy::{
    anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing},
    ecs::system::EntityCommands,
    light::ShadowFilteringMethod,
    prelude::*,
    render::{camera::MipBias, renderer::RenderAdapter},
};

/// Returns whether the temporal path, with its depth and normal history, is active.
pub(super) fn configure(camera: &mut EntityCommands, adapter: Option<&RenderAdapter>) -> bool {
    // Gaussian PCF is stable without relying on history, even on the frame of a cut.
    camera.insert((Msaa::Off, ShadowFilteringMethod::Gaussian));
    if !cfg!(target_arch = "wasm32")
        && adapter.is_some_and(|a| a.get_downlevel_capabilities().is_webgpu_compliant())
    {
        // The official component requires the Halton jitter, depth and velocity passes.
        // Keep the true pixel footprint for existing and authored mip chains.
        camera.insert((TemporalAntiAliasing::default(), MipBias(0.0)));
        info!("World camera uses native-resolution TAA with depth and motion vectors");
        true
    } else {
        camera.insert(Fxaa::default());
        info!("World camera uses native-resolution FXAA");
        false
    }
}
