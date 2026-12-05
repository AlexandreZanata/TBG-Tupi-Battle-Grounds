//! `HumanSkin`: recolours the neutral family atlas and composes overlay layers (ADR-0044 §4).
//!
//! The extension declares no bindless support, so Bevy keeps both halves of the material on the
//! plain bind-group path on every platform (see `scenery::wind` for why mixing modes is unsafe).

use std::collections::HashMap;

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use tbg_world_core::{CharacterAppearance, appearance::SLIDER_MAX};

use super::catalog::{Colored, Named, catalog, srgb};
use super::sidecar::Sidecar;

pub type SkinMaterial = ExtendedMaterial<StandardMaterial, HumanSkin>;

/// Layer index meaning "no overlay".
pub const NO_LAYER: i32 = -1;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
pub struct HumanSkin {
    #[uniform(100)]
    pub data: SkinUniform,
    #[texture(101)]
    #[sampler(102)]
    pub mask: Option<Handle<Image>>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    pub layers: Option<Handle<Image>>,
}

/// Colours are linear RGB. Layer indices are into the family overlay array, [`NO_LAYER`] for none.
#[derive(Clone, Debug, Default, ShaderType, Reflect)]
pub struct SkinUniform {
    /// Target skin colour; `w` is the iris reference luminance.
    pub skin: Vec4,
    /// The atlas's painted skin colour; `w` unused.
    pub reference: Vec4,
    /// The atlas's painted lip colour; `w` unused.
    pub lip_reference: Vec4,
    pub hair: Vec4,
    pub eye: Vec4,
    pub lip: Vec4,
    /// Paint pigment; `w` opacity.
    pub paint: Vec4,
    /// Tattoo ink; `w` opacity.
    pub ink: Vec4,
    /// brow, stubble, scalp, scar.
    pub layers_a: IVec4,
    /// paint, tattoo, freckles, wrinkles.
    pub layers_b: IVec4,
    /// freckles, wrinkles, stubble, scalp strengths (0–1).
    pub amounts: Vec4,
}

impl MaterialExtension for HumanSkin {
    fn fragment_shader() -> ShaderRef {
        "shaders/human_skin.wesl".into()
    }
}

/// Linear RGB of an sRGB colour as a `Vec4` with the given `w`.
pub fn linear(color: Color, w: f32) -> Vec4 {
    let c = color.to_linear();
    Vec4::new(c.red, c.green, c.blue, w)
}

/// Linear luminance of the atlas's neutral grey iris (sRGB 128), the reference the iris tint
/// keeps its painted detail against.
const IRIS_REFERENCE: f32 = 0.216;
/// Lips are the skin tone, slightly deeper and redder, so every tone gets a matching mouth.
const LIP_FROM_SKIN: Vec3 = Vec3::new(0.82, 0.6, 0.58);
const PAINT_OPACITY: f32 = 0.85;
const TATTOO_INK: Color = Color::srgb(0.16, 0.19, 0.24);
const TATTOO_OPACITY: f32 = 0.8;

/// The overlay slot of a catalog entry, or [`NO_LAYER`] when the family has no mask for it.
fn slot(layers: &HashMap<String, u32>, key: Option<String>) -> i32 {
    key.and_then(|key| layers.get(&key).copied())
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(NO_LAYER)
}

/// Every colour and overlay of a recipe; shape is baked separately.
pub fn skin_uniform(look: &CharacterAppearance, sidecar: &Sidecar) -> SkinUniform {
    let catalog = catalog();
    let colour = |items: &[Colored], index: u8| {
        items
            .get(usize::from(index))
            .map_or(Color::WHITE, |item| srgb(&item.srgb))
    };
    let named = |items: &[Named], group: &str, index: u8| {
        // Index 0 of scars and beards is "none"; any id with no mask resolves to no layer.
        items
            .get(usize::from(index))
            .map(|item| format!("{group}.{}", item.id))
    };
    let skin = linear(colour(&catalog.skin_tones, look.skin_tone), IRIS_REFERENCE);
    let lip = (skin.truncate() * LIP_FROM_SKIN).extend(1.0);
    let paint = catalog.paint_pigment(look.paint);
    let tattoo = (look.tattoo > 0)
        .then(|| catalog.tattoos.get(usize::from(look.tattoo)))
        .flatten();
    let hair_style = catalog.hair_styles.get(usize::from(look.hair_style));
    let layers = &sidecar.layers;
    let stubble = slot(
        layers,
        named(&catalog.beard_styles, "stubble", look.beard_style),
    );
    let reference = Vec3::from_array(sidecar.reference.skin_linear).extend(0.0);
    SkinUniform {
        skin,
        reference,
        lip_reference: Vec3::from_array(sidecar.reference.lip_linear).extend(0.0),
        hair: linear(colour(&catalog.hair_colors, look.hair_color), 1.0),
        eye: linear(colour(&catalog.eye_colors, look.eye_color), 1.0),
        lip,
        paint: paint.map_or(Vec4::ZERO, |(_, pigment)| linear(pigment, PAINT_OPACITY)),
        ink: tattoo.map_or(Vec4::ZERO, |_| linear(TATTOO_INK, TATTOO_OPACITY)),
        layers_a: IVec4::new(
            slot(layers, named(&catalog.brow_styles, "brow", look.brow_style)),
            stubble,
            slot(
                layers,
                hair_style.map(|style| format!("scalp.{}", style.id)),
            ),
            slot(
                layers,
                (look.scar > 0)
                    .then(|| named(&catalog.scars, "scar", look.scar))
                    .flatten(),
            ),
        ),
        layers_b: IVec4::new(
            slot(layers, paint.map(|(pattern, _)| format!("paint.{pattern}"))),
            slot(layers, tattoo.map(|tattoo| format!("tattoo.{}", tattoo.id))),
            slot(layers, Some("freckles".into())),
            slot(layers, Some("wrinkles".into())),
        ),
        amounts: Vec4::new(
            f32::from(look.freckles) / f32::from(SLIDER_MAX),
            f32::from(look.wrinkles) / f32::from(SLIDER_MAX),
            if stubble == NO_LAYER { 0.0 } else { 1.0 },
            1.0,
        ),
    }
}
