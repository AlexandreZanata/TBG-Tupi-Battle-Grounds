//! Vertex-bent foliage retains the source glTF PBR finish and GPU instancing.
//!
//! Per-class sway parameters come from [`super::botany::Wind`]; the camera fade reads each
//! mesh's tag (see [`super::canopy::fade_tag`]). The extension is bindless like
//! [`StandardMaterial`]: every foliage
//! material shares one bind group per slab, so the renderer does not switch bind groups (and
//! wgpu and the driver do not re-validate a dozen textures) for each of the many plant
//! materials. Platforms without bindless support fall back to one uniform per material.

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

pub(crate) type Foliage = ExtendedMaterial<StandardMaterial, Breeze>;

/// Bindless index 50 and bindings 100 (index table) and 101 (data array) stay clear of the
/// [`StandardMaterial`] bindings; without bindless the data is the uniform at binding 50.
#[derive(Asset, Reflect, AsBindGroup, Clone, Debug)]
#[data(50, BreezeUniform, binding_array(101))]
#[bindless(index_table(range(50..51), binding(100)))]
pub(crate) struct Breeze {
    pub(crate) flex: Vec4,
    /// Gust Hz, flutter metres, flutter Hz, ripple share (ENV07 per-type wind).
    pub(crate) motion: Vec4,
}

/// GPU layout of [`Breeze`], `Breeze` in `foliage.wesl`.
#[derive(Clone, Default, ShaderType)]
pub(crate) struct BreezeUniform {
    flex: Vec4,
    motion: Vec4,
}

impl From<&Breeze> for BreezeUniform {
    fn from(breeze: &Breeze) -> Self {
        Self {
            flex: breeze.flex,
            motion: breeze.motion,
        }
    }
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
