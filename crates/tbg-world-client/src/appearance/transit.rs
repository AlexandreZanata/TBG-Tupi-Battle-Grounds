//! The transit variants of the human skin and wear materials (ADR-0061): the same bindings and
//! shaders plus the ancestral dissolve, in the main pass and in the prepass and shadow passes.
//!
//! A traveller's skin or wear material is swapped for its variant only while the effect plays,
//! so the shared `SkinMaterial` and `WearMaterial` are never touched and their pipelines keep
//! their cost. The dissolve progress is per mesh instance, in the mesh tag (see
//! `game::transit::dissolve::pack`).

use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use super::material::{HumanSkin, SkinUniform};
use super::wear_material::{DyeUniform, WearDye};

/// Cutoff of the alpha mask every dissolve variant declares. The base material's own flags
/// still decide its alpha test; declaring a mask only makes the depth-only prepass and the
/// shadow pass run the fragment stage, so the silhouette and the shadow dissolve too.
pub const DISSOLVE_MASK: AlphaMode = AlphaMode::Mask(0.5);

pub type SkinTransitMaterial = ExtendedMaterial<StandardMaterial, HumanSkinTransit>;
pub type WearTransitMaterial = ExtendedMaterial<StandardMaterial, WearDyeTransit>;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
pub struct HumanSkinTransit {
    #[uniform(100)]
    pub data: SkinUniform,
    #[texture(101)]
    #[sampler(102)]
    pub mask: Option<Handle<Image>>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    pub layers: Option<Handle<Image>>,
}

impl From<&HumanSkin> for HumanSkinTransit {
    fn from(skin: &HumanSkin) -> Self {
        Self {
            data: skin.data.clone(),
            mask: skin.mask.clone(),
            layers: skin.layers.clone(),
        }
    }
}

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
pub struct WearDyeTransit {
    #[uniform(100)]
    pub data: DyeUniform,
    #[texture(101)]
    #[sampler(102)]
    pub mask: Option<Handle<Image>>,
}

impl From<&WearDye> for WearDyeTransit {
    fn from(dye: &WearDye) -> Self {
        Self {
            data: dye.data,
            mask: dye.mask.clone(),
        }
    }
}

/// The shared shader compiles its dissolve only for a transit variant.
fn define_transit(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(fragment) = descriptor.fragment.as_mut() {
        fragment.shader_defs.push("TRANSIT".into());
    }
}

impl MaterialExtension for HumanSkinTransit {
    fn fragment_shader() -> ShaderRef {
        "shaders/human_skin.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "shaders/transit_dissolve.wesl".into()
    }

    fn alpha_mode() -> Option<AlphaMode> {
        Some(DISSOLVE_MASK)
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        define_transit(descriptor);
        Ok(())
    }
}

impl MaterialExtension for WearDyeTransit {
    fn fragment_shader() -> ShaderRef {
        "shaders/human_wear.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "shaders/transit_dissolve.wesl".into()
    }

    fn alpha_mode() -> Option<AlphaMode> {
        Some(DISSOLVE_MASK)
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        define_transit(descriptor);
        Ok(())
    }
}
