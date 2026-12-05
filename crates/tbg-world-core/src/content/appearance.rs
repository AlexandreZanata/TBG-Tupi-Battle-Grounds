//! The appearance catalog (ADR-0047): the creator's options and the identifier counts a stored
//! recipe is checked against. Every field is presentation only; none sets a gameplay value.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::limited_vec;
use crate::appearance::AppearanceLimits;

/// Every identifier is one recipe byte.
pub(super) const MAX_OPTIONS: usize = 255;
pub(super) const MAX_SLIDER_NAMES: usize = 32;

/// Display names in the two shipped locales.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppearanceName {
    #[serde(rename = "pt-BR")]
    pub pt_br: String,
    #[serde(rename = "en-US")]
    pub en_us: String,
}

/// An option that is only a name (beard, brow, scar and tattoo styles).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppearanceOption {
    pub id: String,
    pub name: AppearanceName,
}

/// A colour option; `srgb` is `#rrggbb`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppearanceSwatch {
    pub id: String,
    pub name: AppearanceName,
    pub srgb: String,
}

/// A face shape is a vector of face sliders; unnamed sliders stay neutral.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceShape {
    pub id: String,
    pub name: AppearanceName,
    pub face: BTreeMap<String, u8>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HairStyle {
    pub id: String,
    pub name: AppearanceName,
    pub texture: String,
    pub length: String,
}

/// A face paint: a pattern mask and its pigment. Only the first entry, `none`, has neither.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacePaint {
    pub id: String,
    pub name: AppearanceName,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub pigment: Option<String>,
}

/// A starting look; `preset` in the recipe only records which one was picked.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppearancePreset {
    pub id: String,
    pub name: AppearanceName,
    /// The legacy baked human this look replaces (`content/appearances.json`), if any.
    pub legacy_appearance: Option<String>,
    pub frame: String,
    #[serde(default)]
    pub body: BTreeMap<String, u8>,
    #[serde(default)]
    pub face: BTreeMap<String, u8>,
    pub face_shape: String,
    pub skin_tone: String,
    pub eye_color: String,
    pub hair_style: String,
    pub hair_color: String,
    pub beard_style: String,
    pub brow_style: String,
    pub wrinkles: u8,
    pub freckles: u8,
    pub scar: String,
    pub paint: String,
    pub tattoo: String,
}

/// The height the recipe's first body slider spans, in metres.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HeightRange {
    pub(super) min: serde_json::Number,
    pub(super) max: serde_json::Number,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Permanence {
    pub(super) permanent: Vec<String>,
    pub(super) groomable: Vec<String>,
}

/// `content/appearance/catalog.json`. Entries only append, so a stored recipe keeps its meaning.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppearanceDefinition {
    pub(crate) schema_version: u16,
    pub(crate) id: String,
    pub(super) recipe_schema: u16,
    pub(super) recipe_bytes: u16,
    pub(super) height_m: HeightRange,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_SLIDER_NAMES>")]
    pub(super) body_sliders: Vec<String>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_SLIDER_NAMES>")]
    pub(super) face_sliders: Vec<String>,
    pub(super) permanence: Permanence,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub face_shapes: Vec<FaceShape>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub skin_tones: Vec<AppearanceSwatch>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub eye_colors: Vec<AppearanceSwatch>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub hair_colors: Vec<AppearanceSwatch>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub hair_styles: Vec<HairStyle>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub beard_styles: Vec<AppearanceOption>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub brow_styles: Vec<AppearanceOption>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub scars: Vec<AppearanceOption>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub paints: Vec<FacePaint>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub tattoos: Vec<AppearanceOption>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OPTIONS>")]
    pub presets: Vec<AppearancePreset>,
    /// ADR-0048: cloth and leather dyes for worn pieces; the first, `natural`, keeps the
    /// authored colour and has no swatch.
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_DYES>")]
    pub dyes: Vec<Dye>,
}

/// Most dyes a worn piece can name (`explorer_outfit.dye` is checked below this).
pub const MAX_DYES: usize = 64;

/// A dye for worn pieces; `srgb` is `#rrggbb`, absent only on `natural`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dye {
    pub id: String,
    pub name: AppearanceName,
    #[serde(default)]
    pub srgb: Option<String>,
}

impl AppearanceDefinition {
    /// The identifier counts every stored or received recipe must fall under. Validation keeps
    /// each list at most 255 long, so the narrowing never saturates.
    pub fn limits(&self) -> AppearanceLimits {
        let count = |len: usize| u8::try_from(len).unwrap_or(u8::MAX);
        AppearanceLimits {
            presets: count(self.presets.len()),
            face_shapes: count(self.face_shapes.len()),
            skin_tones: count(self.skin_tones.len()),
            eye_colors: count(self.eye_colors.len()),
            hair_styles: count(self.hair_styles.len()),
            hair_colors: count(self.hair_colors.len()),
            beard_styles: count(self.beard_styles.len()),
            brow_styles: count(self.brow_styles.len()),
            scars: count(self.scars.len()),
            paints: count(self.paints.len()),
            tattoos: count(self.tattoos.len()),
        }
    }

    /// How many dyes a worn piece may name.
    pub fn dye_count(&self) -> u8 {
        u8::try_from(self.dyes.len()).unwrap_or(u8::MAX)
    }
}
