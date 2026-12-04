//! Vertex-bent foliage retains the source glTF PBR finish and GPU instancing.
//!
//! Per-class sway parameters come from [`super::botany::Wind`]; the camera fade is driven by
//! [`super::canopy`].

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub(crate) type Foliage = ExtendedMaterial<StandardMaterial, Breeze>;

#[derive(Asset, Reflect, AsBindGroup, Clone, Debug)]
pub(crate) struct Breeze {
    #[uniform(100)]
    pub(crate) flex: Vec4,
    /// Fade amount, focus depth (m), hole radius and hole rise (screen heights).
    #[uniform(101)]
    pub(crate) camera_fade: Vec4,
    /// Gust Hz, flutter metres, flutter Hz, ripple share (ENV07 per-type wind).
    #[uniform(102)]
    pub(crate) motion: Vec4,
}

impl MaterialExtension for Breeze {
    fn fragment_shader() -> ShaderRef {
        "shaders/leaf_surface.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        Self::fragment_shader()
    }

    fn vertex_shader() -> ShaderRef {
        "shaders/foliage.wesl".into()
    }
}
