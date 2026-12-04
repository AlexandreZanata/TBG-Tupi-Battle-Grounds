//! Vertex-bent foliage retains the source glTF PBR finish and GPU instancing.
//!
//! Per-class sway parameters come from [`super::botany::Wind`]; the camera fade reads each
//! mesh's tag (see [`super::canopy::fade_tag`]). The extension is bindless like
//! [`StandardMaterial`]: every foliage
//! material shares one bind group per slab, so the renderer does not switch bind groups (and
//! wgpu and the driver do not re-validate a dozen textures) for each of the many plant
//! materials. Platforms without bindless support fall back to one uniform per material.

use bevy::{
    ecs::system::SystemParamItem,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, AsBindGroupError, BindGroupBuilder, BindGroupLayout, BindGroupLayoutEntry,
            BindlessDescriptor, BindlessSlabResourceLimit, ShaderType,
        },
        renderer::RenderDevice,
    },
    shader::ShaderRef,
};

pub(crate) type Foliage = ExtendedMaterial<StandardMaterial, Breeze>;

/// Per-material wind, bindless exactly when the base [`StandardMaterial`] is.
///
/// Bevy 0.20 lets each half of an `ExtendedMaterial` decide bindless on its own, and
/// `StandardMaterial` also needs room for its samplers in binding arrays. The Windows software
/// adapter (WARP) therefore ran the base without bindless and the sampler-free wind data with
/// it; the layout and the bind group disagreed ("14 bindings, layout has 15") and the client
/// quit entering the world. Forwarding with `force_no_bindless` keeps both halves on one path.
#[derive(Asset, Reflect, Clone, Debug)]
pub(crate) struct Breeze(BreezeData);

impl Breeze {
    pub(crate) fn new(flex: Vec4, motion: Vec4) -> Self {
        Self(BreezeData { flex, motion })
    }
}

impl AsBindGroup for Breeze {
    type Data = <BreezeData as AsBindGroup>::Data;
    type Param = <BreezeData as AsBindGroup>::Param;

    fn bindless_slot_count() -> Option<BindlessSlabResourceLimit> {
        BreezeData::bindless_slot_count()
    }

    fn bindless_supported(render_device: &RenderDevice) -> bool {
        BreezeData::bindless_supported(render_device)
            && StandardMaterial::bindless_supported(render_device)
    }

    fn label() -> &'static str {
        BreezeData::label()
    }

    fn bind_group_data(&self) -> Self::Data {
        self.0.bind_group_data()
    }

    fn build_bind_group(
        &self,
        layout: &BindGroupLayout,
        render_device: &RenderDevice,
        param: &mut SystemParamItem<'_, '_, Self::Param>,
        force_no_bindless: bool,
        output: &mut BindGroupBuilder,
    ) -> Result<(), AsBindGroupError> {
        let force_no_bindless = force_no_bindless || !Self::bindless_supported(render_device);
        self.0
            .build_bind_group(layout, render_device, param, force_no_bindless, output)
    }

    fn bind_group_layout_entries(
        render_device: &RenderDevice,
        force_no_bindless: bool,
    ) -> Vec<BindGroupLayoutEntry> {
        let force_no_bindless = force_no_bindless || !Self::bindless_supported(render_device);
        BreezeData::bind_group_layout_entries(render_device, force_no_bindless)
    }

    fn bindless_descriptor() -> Option<BindlessDescriptor> {
        BreezeData::bindless_descriptor()
    }
}

/// Bindless index 50 and bindings 100 (index table) and 101 (data array) stay clear of the
/// [`StandardMaterial`] bindings; without bindless the data is the uniform at binding 50.
#[derive(Reflect, AsBindGroup, Clone, Debug)]
#[data(50, BreezeUniform, binding_array(101))]
#[bindless(index_table(range(50..51), binding(100)))]
pub(crate) struct BreezeData {
    flex: Vec4,
    /// Gust Hz, flutter metres, flutter Hz, ripple share (ENV07 per-type wind).
    motion: Vec4,
}

/// GPU layout of [`Breeze`], `Breeze` in `foliage.wesl`.
#[derive(Clone, Default, ShaderType)]
pub(crate) struct BreezeUniform {
    flex: Vec4,
    motion: Vec4,
}

impl From<&BreezeData> for BreezeUniform {
    fn from(breeze: &BreezeData) -> Self {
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
