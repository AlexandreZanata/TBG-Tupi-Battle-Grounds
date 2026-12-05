//! `HumanSkin`: recolours the neutral family atlas and composes overlay layers (ADR-0047 §4).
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
    /// How much of the atlas's sculpted relief shows: `x` normal-map strength, `y` baked occlusion
    /// strength (1 as published). Soft, heavy bodies show less of the lean canonical's muscle.
    pub relief: Vec4,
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
/// Lips are the skin tone, deeper and rosier: they keep more blue than green, so the lightest
/// tones get a rose mouth rather than an orange one.
const LIP_FROM_SKIN: Vec3 = Vec3::new(0.78, 0.48, 0.62);
/// Skin luminance above this knee is halved, so the lightest catalog tones stay a plausible skin
/// albedo: ivory at its swatch value is brighter than real skin and read chalk-white in daylight.
/// Darker tones are untouched and the order and hue of every tone are kept.
const SKIN_KNEE: f32 = 0.35;
const SKIN_ABOVE_KNEE: f32 = 0.5;
const PAINT_OPACITY: f32 = 0.85;
const TATTOO_INK: Color = Color::srgb(0.16, 0.19, 0.24);
const TATTOO_OPACITY: f32 = 0.8;
/// The atlas bakes the lean canonical's muscle, shoulder blades and rib relief into its normals and
/// occlusion. Body softness (fat, mass and belly above neutral, less what muscle restores) fades
/// them so a heavy back reads as one soft volume, never as dry shoulder blades under fat.
const SOFTNESS: [(usize, f32); 4] = [(2, 0.60), (1, 0.30), (6, 0.20), (3, -0.35)];
const RELIEF_FADE: f32 = 0.6;
const OCCLUSION_FADE: f32 = 0.5;

/// Compresses a linear skin colour's luminance above [`SKIN_KNEE`]; `w` is kept.
fn skin_albedo(colour: Vec4) -> Vec4 {
    let rgb = colour.truncate();
    let luminance = rgb.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    if luminance <= SKIN_KNEE {
        return colour;
    }
    let wanted = SKIN_KNEE + (luminance - SKIN_KNEE) * SKIN_ABOVE_KNEE;
    (rgb * (wanted / luminance)).extend(colour.w)
}

/// Normal and occlusion strengths of the baked relief for this recipe's body.
fn relief(look: &CharacterAppearance) -> Vec4 {
    let above = |slider: usize| {
        let value = f32::from(look.body.get(slider).copied().unwrap_or(SLIDER_MAX / 2));
        ((value - 50.0) / 50.0).max(0.0)
    };
    let softness = SOFTNESS
        .iter()
        .map(|(slider, share)| above(*slider) * share)
        .sum::<f32>()
        .clamp(0.0, 1.0);
    Vec4::new(
        1.0 - RELIEF_FADE * softness,
        1.0 - OCCLUSION_FADE * softness,
        0.0,
        0.0,
    )
}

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
    let skin = skin_albedo(linear(
        colour(&catalog.skin_tones, look.skin_tone),
        IRIS_REFERENCE,
    ));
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
        relief: relief(look),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_bodies_fade_the_lean_relief_and_lean_ones_keep_it() {
        let mut look = CharacterAppearance::default();
        assert_eq!(relief(&look), Vec4::new(1.0, 1.0, 0.0, 0.0));
        look.body[2] = 100; // fat
        look.body[1] = 100; // mass
        let heavy = relief(&look);
        assert!(heavy.x < 0.6 && heavy.y < 0.7, "{heavy}");
        look.body[3] = 100; // muscle gives definition back
        assert!(relief(&look).x > heavy.x);
        look.body = [0; 13];
        assert_eq!(
            relief(&look).x,
            1.0,
            "slight bodies keep the published relief"
        );
    }

    #[test]
    fn adr0047_light_skin_tones_compress_and_every_tone_keeps_its_order() {
        let luminance = |tone: &Colored| {
            skin_albedo(linear(srgb(&tone.srgb), 1.0))
                .truncate()
                .dot(Vec3::new(0.2126, 0.7152, 0.0722))
        };
        let tones: Vec<f32> = catalog().skin_tones.iter().map(luminance).collect();
        assert_eq!(tones.len(), 16);
        assert!(
            tones.windows(2).all(|pair| pair[0] > pair[1]),
            "the catalog runs light to dark and stays distinct: {tones:?}"
        );
        assert!(tones[0] < 0.55, "ivory stays a plausible skin albedo");
        let darkest = catalog()
            .skin_tones
            .last()
            .map(|tone| linear(srgb(&tone.srgb), 1.0));
        assert_eq!(
            darkest.map(skin_albedo),
            darkest,
            "dark tones are untouched"
        );
    }
}
