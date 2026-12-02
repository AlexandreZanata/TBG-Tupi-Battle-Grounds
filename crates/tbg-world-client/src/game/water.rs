//! Analytical reflective forest pond material (AAA Visual Polish).
//!
//! Uses one lightweight fragment shader over a subdivided organic pond mesh
//! (vertex color red = shore-to-center depth). Zero extra textures or render
//! passes; identical across Linux, Windows and WebGL2.

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

pub(super) type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterSurface>;

const SHADER: &str = "shaders/water.wesl";

#[derive(Clone, Copy, Debug, ShaderType, Reflect)]
pub(super) struct WaterParams {
    /// Deep pond center linear RGB + ripple normal strength in `w`.
    pub deep_color: Vec4,
    /// Shallow muddy shore linear RGB + animation speed in `w`.
    pub shallow_color: Vec4,
    /// Reflected open sky linear RGB + wispy cloud intensity in `w`.
    pub sky_color: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(super) struct WaterSurface {
    #[uniform(100)]
    pub params: WaterParams,
}

impl MaterialExtension for WaterSurface {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) fn pond_material(wallow: bool) -> WaterMaterial {
    ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::srgba(0.10, 0.22, 0.28, 0.92),
            perceptual_roughness: 0.07,
            reflectance: 0.72,
            alpha_mode: AlphaMode::Blend,
            ..default()
        },
        extension: WaterSurface {
            params: WaterParams {
                deep_color: if wallow {
                    Vec4::new(0.058, 0.072, 0.036, 0.82)
                } else {
                    Vec4::new(0.008, 0.058, 0.052, 1.18)
                },
                shallow_color: if wallow {
                    Vec4::new(0.125, 0.088, 0.044, 0.48)
                } else {
                    Vec4::new(0.140, 0.125, 0.062, 0.78)
                },
                sky_color: Vec4::new(0.26, 0.44, 0.58, 0.46),
            },
        },
    }
}
