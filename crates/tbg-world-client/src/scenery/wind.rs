//! Vertex-bent foliage retains the source glTF PBR finish and GPU instancing.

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
    #[uniform(101)]
    pub(crate) camera_fade: Vec4,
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
