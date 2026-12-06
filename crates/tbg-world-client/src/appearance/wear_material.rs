//! `WearDye`: the ADR-0056 wear module material, the module's own standard material with its dye
//! applied through the ART-017 mask (the metallicRoughness texture's R channel).
//!
//! The extension declares no bindless support, like `HumanSkin`, so both halves stay on the plain
//! bind-group path on every platform.

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

pub type WearMaterial = ExtendedMaterial<StandardMaterial, WearDye>;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
pub struct WearDye {
    #[uniform(100)]
    pub data: DyeUniform,
    /// The module's metallicRoughness texture; without one nothing is dyed.
    #[texture(101)]
    #[sampler(102)]
    pub mask: Option<Handle<Image>>,
}

#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct DyeUniform {
    /// Linear dye colour; `w` is 1 for a dye, 0 for the natural colour.
    pub color: Vec4,
}

impl MaterialExtension for WearDye {
    fn fragment_shader() -> ShaderRef {
        "shaders/human_wear.wesl".into()
    }
}

/// The module's material with `dye` applied (0 natural keeps the authored colours).
pub fn wear_material(base: StandardMaterial, dye: u8) -> WearMaterial {
    let mask = base.metallic_roughness_texture.clone();
    let color = super::wear::dye_color(dye)
        .filter(|_| mask.is_some())
        .map_or(Vec4::ZERO, |color| super::material::linear(color, 1.0));
    WearMaterial {
        base,
        extension: WearDye {
            data: DyeUniform { color },
            mask,
        },
    }
}
