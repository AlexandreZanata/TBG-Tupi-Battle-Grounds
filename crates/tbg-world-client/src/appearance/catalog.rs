//! The creator's view of `content/appearance/catalog.json`: names, colours, styles and presets.

use std::{collections::BTreeMap, sync::LazyLock};

use bevy::prelude::*;
use serde::Deserialize;
use tbg_world_core::{
    AppearanceLimits, BodyFrame, CharacterAppearance,
    appearance::{BODY_SLIDER_NAMES, FACE_SLIDER_NAMES, SLIDER_MAX, SLIDER_NEUTRAL},
};

use crate::game::i18n::Locale;

type Names = BTreeMap<String, String>;

#[derive(Deserialize, Debug)]
pub struct Named {
    pub id: String,
    pub name: Names,
}

#[derive(Deserialize, Debug)]
pub struct Colored {
    pub id: String,
    pub name: Names,
    pub srgb: String,
}

/// ADR-0048: a shared dye; natural (first) has no colour of its own.
#[derive(Deserialize, Debug)]
pub struct Dye {
    pub id: String,
    pub name: Names,
    #[serde(default)]
    pub srgb: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct HairStyle {
    pub id: String,
    pub name: Names,
    pub texture: String,
    pub length: String,
}

#[derive(Deserialize, Debug)]
pub struct FaceShape {
    pub id: String,
    pub name: Names,
    pub face: BTreeMap<String, u8>,
}

#[derive(Deserialize, Debug)]
pub struct Paint {
    pub id: String,
    pub name: Names,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub pigment: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct Preset {
    pub id: String,
    pub name: Names,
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

#[derive(Deserialize, Debug)]
pub struct AppearanceCatalog {
    pub face_shapes: Vec<FaceShape>,
    pub skin_tones: Vec<Colored>,
    pub eye_colors: Vec<Colored>,
    pub hair_colors: Vec<Colored>,
    pub hair_styles: Vec<HairStyle>,
    pub beard_styles: Vec<Named>,
    pub brow_styles: Vec<Named>,
    pub scars: Vec<Named>,
    pub paints: Vec<Paint>,
    pub tattoos: Vec<Named>,
    pub presets: Vec<Preset>,
    #[serde(default)]
    pub dyes: Vec<Dye>,
}

static CATALOG: LazyLock<AppearanceCatalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../content/appearance/catalog.json"))
        .expect("the shipped appearance catalog is checked by tests")
});

/// The shipped catalog; parsed once.
pub fn catalog() -> &'static AppearanceCatalog {
    &CATALOG
}

pub fn localized(names: &Names, locale: Locale) -> &str {
    names
        .get(locale.code())
        .or_else(|| names.values().next())
        .map_or("", String::as_str)
}

/// `#rrggbb` to a colour; malformed text is magenta so it is noticed, never a panic.
pub fn srgb(hex: &str) -> Color {
    let channel = |at: usize| {
        hex.get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };
    match (hex.starts_with('#'), channel(1), channel(3), channel(5)) {
        (true, Some(r), Some(g), Some(b)) => Color::srgb_u8(r, g, b),
        _ => Color::srgb(1.0, 0.0, 1.0),
    }
}

fn count<T>(items: &[T]) -> u8 {
    u8::try_from(items.len()).unwrap_or(u8::MAX)
}

fn position<T>(items: &[T], id: &str, key: impl Fn(&T) -> &str) -> u8 {
    items
        .iter()
        .position(|item| key(item) == id)
        .and_then(|index| u8::try_from(index).ok())
        .unwrap_or(0)
}

impl AppearanceCatalog {
    pub fn limits(&self) -> AppearanceLimits {
        AppearanceLimits {
            presets: count(&self.presets),
            face_shapes: count(&self.face_shapes),
            skin_tones: count(&self.skin_tones),
            eye_colors: count(&self.eye_colors),
            hair_styles: count(&self.hair_styles),
            hair_colors: count(&self.hair_colors),
            beard_styles: count(&self.beard_styles),
            brow_styles: count(&self.brow_styles),
            scars: count(&self.scars),
            paints: count(&self.paints),
            tattoos: count(&self.tattoos),
        }
    }

    /// The recipe a preset starts from; unknown ids fall back to the first entry.
    pub fn preset(&self, index: usize) -> CharacterAppearance {
        let Some(preset) = self.presets.get(index) else {
            return CharacterAppearance::default();
        };
        let mut body = [SLIDER_NEUTRAL; BODY_SLIDER_NAMES.len()];
        for (slot, name) in body.iter_mut().zip(BODY_SLIDER_NAMES) {
            *slot = preset
                .body
                .get(name)
                .copied()
                .unwrap_or(SLIDER_NEUTRAL)
                .min(SLIDER_MAX);
        }
        let mut face = [SLIDER_NEUTRAL; FACE_SLIDER_NAMES.len()];
        for (slot, name) in face.iter_mut().zip(FACE_SLIDER_NAMES) {
            *slot = preset
                .face
                .get(name)
                .copied()
                .unwrap_or(SLIDER_NEUTRAL)
                .min(SLIDER_MAX);
        }
        CharacterAppearance {
            frame: if preset.frame == "feminine" {
                BodyFrame::Feminine
            } else {
                BodyFrame::Masculine
            },
            preset: u8::try_from(index).unwrap_or(0),
            body,
            face,
            face_shape: position(&self.face_shapes, &preset.face_shape, |s| &s.id),
            skin_tone: position(&self.skin_tones, &preset.skin_tone, |s| &s.id),
            eye_color: position(&self.eye_colors, &preset.eye_color, |s| &s.id),
            hair_style: position(&self.hair_styles, &preset.hair_style, |s| &s.id),
            hair_color: position(&self.hair_colors, &preset.hair_color, |s| &s.id),
            beard_style: position(&self.beard_styles, &preset.beard_style, |s| &s.id),
            brow_style: position(&self.brow_styles, &preset.brow_style, |s| &s.id),
            wrinkles: preset.wrinkles.min(SLIDER_MAX),
            freckles: preset.freckles.min(SLIDER_MAX),
            scar: position(&self.scars, &preset.scar, |s| &s.id),
            paint: position(&self.paints, &preset.paint, |s| &s.id),
            tattoo: position(&self.tattoos, &preset.tattoo, |s| &s.id),
        }
    }

    /// The preset that reproduces a legacy roster look, if any.
    pub fn legacy_preset(&self, legacy_id: &str) -> Option<usize> {
        self.presets
            .iter()
            .position(|preset| preset.legacy_appearance.as_deref() == Some(legacy_id))
    }

    /// The face slider vector a recipe resolves to: its shape plus the recipe's offsets.
    pub fn resolved_face(&self, recipe: &CharacterAppearance) -> [u8; FACE_SLIDER_NAMES.len()] {
        let shape = self.face_shapes.get(usize::from(recipe.face_shape));
        let mut face = recipe.face;
        for (slot, name) in face.iter_mut().zip(FACE_SLIDER_NAMES) {
            let base = shape
                .and_then(|shape| shape.face.get(name).copied())
                .unwrap_or(SLIDER_NEUTRAL);
            let value = i16::from(base) + i16::from(*slot) - i16::from(SLIDER_NEUTRAL);
            *slot = value.clamp(0, i16::from(SLIDER_MAX)) as u8;
        }
        face
    }

    pub fn paint_pigment(&self, index: u8) -> Option<(&str, Color)> {
        let paint = self.paints.get(usize::from(index))?;
        Some((paint.pattern.as_deref()?, srgb(paint.pigment.as_deref()?)))
    }

    /// A plausible random look: sliders cluster near neutral, so extremes stay rare.
    pub fn random(&self, mut next: impl FnMut() -> u32) -> CharacterAppearance {
        let mut pick = |n: u8| (next() % u32::from(n.max(1))) as u8;
        let limits = self.limits();
        let frame = if pick(2) == 0 {
            BodyFrame::Masculine
        } else {
            BodyFrame::Feminine
        };
        let mut slider = || {
            let sum: u32 = (0..3).map(|_| u32::from(pick(101))).sum();
            (sum / 3) as u8
        };
        let body = std::array::from_fn(|_| slider());
        let face = std::array::from_fn(|_| slider());
        let beard = if frame == BodyFrame::Feminine && pick(8) != 0 {
            0
        } else {
            pick(limits.beard_styles)
        };
        let mark = |n: u8, roll: u8| if roll < 3 { roll % n.max(1) } else { 0 };
        CharacterAppearance {
            frame,
            preset: 0,
            body,
            face,
            face_shape: pick(limits.face_shapes),
            skin_tone: pick(limits.skin_tones),
            eye_color: pick(limits.eye_colors),
            hair_style: pick(limits.hair_styles),
            hair_color: pick(limits.hair_colors.saturating_sub(2)),
            beard_style: beard,
            brow_style: pick(limits.brow_styles),
            wrinkles: pick(41),
            freckles: if pick(4) == 0 { pick(61) } else { 0 },
            scar: mark(limits.scars, pick(12)),
            paint: mark(limits.paints, pick(10)),
            tattoo: mark(limits.tattoos, pick(14)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0047_shipped_catalog_matches_recipe_limits_and_presets_validate() {
        let catalog = catalog();
        let limits = catalog.limits();
        assert_eq!(
            (
                limits.face_shapes,
                limits.skin_tones,
                limits.eye_colors,
                limits.hair_styles
            ),
            (12, 16, 10, 24)
        );
        assert_eq!(
            (
                limits.hair_colors,
                limits.beard_styles,
                limits.scars,
                limits.paints,
                limits.tattoos
            ),
            (12, 12, 13, 17, 13)
        );
        for index in 0..catalog.presets.len() {
            let recipe = catalog.preset(index);
            assert_eq!(recipe.validate(&limits), Ok(()), "preset {index}");
        }
        for id in ["human_base", "frontier_soldier", "relic_scout"] {
            assert!(catalog.legacy_preset(id).is_some(), "{id} keeps a preset");
        }
        let mut seed = 7u32;
        for _ in 0..200 {
            let recipe = catalog.random(|| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                seed >> 8
            });
            assert_eq!(recipe.validate(&limits), Ok(()));
        }
    }

    #[test]
    fn adr0047_face_shape_offsets_clamp() {
        let catalog = catalog();
        let mut recipe = catalog.preset(0);
        recipe.face_shape = 1; // round: width 70
        recipe.face[0] = 100;
        assert_eq!(catalog.resolved_face(&recipe)[0], 100);
        recipe.face[0] = 0;
        assert_eq!(catalog.resolved_face(&recipe)[0], 20);
        assert_eq!(srgb("#ff0000"), Color::srgb_u8(255, 0, 0));
        assert_eq!(srgb("bad"), Color::srgb(1.0, 0.0, 1.0));
    }
}
