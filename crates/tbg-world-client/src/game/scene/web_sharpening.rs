//! The world camera's RCAS uniform adapter for WebGL2.

use bevy::{
    anti_alias::{fxaa::fxaa, smaa::smaa},
    core_pipeline::{Core3dSystems, fullscreen_material::FullscreenMaterial},
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

/// Bevy 0.20.1 uploads a four-byte CAS uniform that WebGL2 refuses. The
/// fullscreen material keeps the original RCAS taps, sampler and pass ordering.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub(crate) struct WorldSharpening {
    pub(super) strength: Vec4,
}

impl FullscreenMaterial for WorldSharpening {
    fn fragment_shader() -> ShaderRef {
        "shaders/world_sharpening.wesl".into()
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core3dSystems::PostProcess)
            .after(fxaa)
            .after(smaa)
    }
}
