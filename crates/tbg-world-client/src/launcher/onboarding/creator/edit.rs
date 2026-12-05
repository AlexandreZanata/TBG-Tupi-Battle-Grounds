//! The recipe fields a creator control addresses: quantized sliders and catalog choices.

use std::collections::BTreeMap;

use bevy::color::Color;
use tbg_world_core::CharacterAppearance;

use crate::appearance::catalog::{catalog, srgb};

/// Localized catalog names, keyed by locale code.
pub(super) type Names = BTreeMap<String, String>;

/// One 0–100 slider of the recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::launcher) enum Slider {
    /// Index into `BODY_SLIDER_NAMES`; index 0 is the height.
    Body(u8),
    /// Index into `FACE_SLIDER_NAMES`: an offset from the face shape, 50 neutral.
    Face(u8),
    Wrinkles,
    Freckles,
}

impl Slider {
    pub(super) fn get(self, recipe: &CharacterAppearance) -> u8 {
        let mut copy = *recipe;
        self.slot(&mut copy).map_or(0, |value| *value)
    }

    pub(super) fn slot(self, recipe: &mut CharacterAppearance) -> Option<&mut u8> {
        match self {
            Self::Body(index) => recipe.body.get_mut(usize::from(index)),
            Self::Face(index) => recipe.face.get_mut(usize::from(index)),
            Self::Wrinkles => Some(&mut recipe.wrinkles),
            Self::Freckles => Some(&mut recipe.freckles),
        }
    }
}

/// One catalog choice of the recipe; its value is an index into a catalog list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::launcher) enum Feature {
    FaceShape,
    SkinTone,
    EyeColor,
    HairStyle,
    HairColor,
    Beard,
    Brow,
    Scar,
    Paint,
    Tattoo,
}

impl Feature {
    pub(super) fn get(self, recipe: &CharacterAppearance) -> u8 {
        let mut copy = *recipe;
        *self.slot(&mut copy)
    }

    pub(super) fn slot(self, recipe: &mut CharacterAppearance) -> &mut u8 {
        match self {
            Self::FaceShape => &mut recipe.face_shape,
            Self::SkinTone => &mut recipe.skin_tone,
            Self::EyeColor => &mut recipe.eye_color,
            Self::HairStyle => &mut recipe.hair_style,
            Self::HairColor => &mut recipe.hair_color,
            Self::Beard => &mut recipe.beard_style,
            Self::Brow => &mut recipe.brow_style,
            Self::Scar => &mut recipe.scar,
            Self::Paint => &mut recipe.paint,
            Self::Tattoo => &mut recipe.tattoo,
        }
    }

    /// Colours are picked from swatches; every other choice is a named chip.
    pub(super) fn swatches(self) -> bool {
        matches!(self, Self::SkinTone | Self::EyeColor | Self::HairColor)
    }

    /// The catalog entries this feature chooses from, in recipe order, with a colour where the
    /// entry has one (a swatch, or a paint's pigment).
    pub(super) fn options(self) -> Vec<(&'static Names, Option<Color>)> {
        let catalog = catalog();
        match self {
            Self::FaceShape => catalog
                .face_shapes
                .iter()
                .map(|e| (&e.name, None))
                .collect(),
            Self::SkinTone => colored(&catalog.skin_tones),
            Self::EyeColor => colored(&catalog.eye_colors),
            Self::HairStyle => catalog
                .hair_styles
                .iter()
                .map(|e| (&e.name, None))
                .collect(),
            Self::HairColor => colored(&catalog.hair_colors),
            Self::Beard => named(&catalog.beard_styles),
            Self::Brow => named(&catalog.brow_styles),
            Self::Scar => named(&catalog.scars),
            Self::Paint => catalog
                .paints
                .iter()
                .map(|e| (&e.name, e.pigment.as_deref().map(srgb)))
                .collect(),
            Self::Tattoo => named(&catalog.tattoos),
        }
    }
}

fn named(
    entries: &'static [crate::appearance::catalog::Named],
) -> Vec<(&'static Names, Option<Color>)> {
    entries.iter().map(|e| (&e.name, None)).collect()
}

fn colored(
    entries: &'static [crate::appearance::catalog::Colored],
) -> Vec<(&'static Names, Option<Color>)> {
    entries
        .iter()
        .map(|e| (&e.name, Some(srgb(&e.srgb))))
        .collect()
}
