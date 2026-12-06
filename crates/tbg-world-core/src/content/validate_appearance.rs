//! Shape, identity and reference checks for the appearance catalog (ADR-0047).

use std::collections::{BTreeMap, BTreeSet};

use super::appearance::{AppearanceDefinition, AppearancePreset};
use super::{CatalogError, CatalogErrorClass as Error, valid_key};
use crate::appearance::{
    APPEARANCE_BYTES, APPEARANCE_SCHEMA, BODY_SLIDER_NAMES, FACE_SLIDER_NAMES, HEIGHT_MIN_MM,
    HEIGHT_STEP_MM, SLIDER_MAX,
};

/// The recipe fields a permanence rule may name.
const RECIPE_FIELDS: [&str; 15] = [
    "frame",
    "body",
    "face",
    "face_shape",
    "skin_tone",
    "eye_color",
    "hair_style",
    "hair_color",
    "beard_style",
    "brow_style",
    "wrinkles",
    "freckles",
    "scar",
    "paint",
    "tattoo",
];

fn invalid(class: Error, field: &'static str, key: &str) -> CatalogError {
    CatalogError::for_definition(class, field, key)
}

pub(super) fn validate_appearance(definition: &AppearanceDefinition) -> Result<(), CatalogError> {
    let key = definition.id.as_str();
    validate_recipe_shape(definition)?;
    validate_permanence(definition)?;
    let lists: [(&'static str, Vec<&str>); 11] = [
        ("face_shapes", ids(&definition.face_shapes, |e| &e.id)),
        ("skin_tones", ids(&definition.skin_tones, |e| &e.id)),
        ("eye_colors", ids(&definition.eye_colors, |e| &e.id)),
        ("hair_styles", ids(&definition.hair_styles, |e| &e.id)),
        ("hair_colors", ids(&definition.hair_colors, |e| &e.id)),
        ("beard_styles", ids(&definition.beard_styles, |e| &e.id)),
        ("brow_styles", ids(&definition.brow_styles, |e| &e.id)),
        ("scars", ids(&definition.scars, |e| &e.id)),
        ("paints", ids(&definition.paints, |e| &e.id)),
        ("tattoos", ids(&definition.tattoos, |e| &e.id)),
        ("presets", ids(&definition.presets, |e| &e.id)),
    ];
    for (field, list) in &lists {
        validate_ids(field, list, key)?;
    }
    // Index 0 of every optional feature means its absence (ADR-0047 recipe table).
    for (field, list) in [
        ("beard_styles", &lists[5].1),
        ("scars", &lists[7].1),
        ("paints", &lists[8].1),
        ("tattoos", &lists[9].1),
    ] {
        if list.first() != Some(&"none") {
            return Err(invalid(Error::InvalidDefinition, field, key));
        }
    }
    for swatches in [
        &definition.skin_tones,
        &definition.eye_colors,
        &definition.hair_colors,
    ] {
        if !swatches.iter().all(|swatch| srgb(&swatch.srgb)) {
            return Err(invalid(Error::InvalidDefinition, "srgb", key));
        }
    }
    validate_paints(definition)?;
    validate_dyes(definition)?;
    for shape in &definition.face_shapes {
        sliders(&shape.face, &FACE_SLIDER_NAMES)
            .then_some(())
            .ok_or_else(|| invalid(Error::InvalidReference, "face_shapes.face", &shape.id))?;
    }
    for preset in &definition.presets {
        validate_preset(preset, &lists)?;
    }
    Ok(())
}

/// ADR-0056: unique dyes, `natural` first with no swatch, every other with one.
fn validate_dyes(definition: &AppearanceDefinition) -> Result<(), CatalogError> {
    let key = definition.id.as_str();
    if definition.dyes.is_empty() {
        return Ok(());
    }
    validate_ids("dyes", &ids(&definition.dyes, |e| &e.id), key)?;
    let mut dyes = definition.dyes.iter();
    let natural = dyes
        .next()
        .is_none_or(|dye| dye.id == "natural" && dye.srgb.is_none());
    if !natural || !dyes.all(|dye| dye.srgb.as_deref().is_some_and(srgb)) {
        return Err(invalid(Error::InvalidDefinition, "dyes", key));
    }
    Ok(())
}

fn ids<T>(list: &[T], id: impl Fn(&T) -> &String) -> Vec<&str> {
    list.iter().map(|entry| id(entry).as_str()).collect()
}

fn validate_ids(field: &'static str, list: &[&str], key: &str) -> Result<(), CatalogError> {
    if list.is_empty() || list.len() > usize::from(u8::MAX) {
        return Err(invalid(Error::InvalidTopology, field, key));
    }
    let mut seen = BTreeSet::new();
    for id in list {
        if !valid_key(id) {
            return Err(invalid(Error::InvalidKey, field, id));
        }
        if !seen.insert(*id) {
            return Err(invalid(Error::DuplicateDefinition, field, id));
        }
    }
    Ok(())
}

/// The catalog describes the recipe this build encodes: schema, size, slider order and height.
fn validate_recipe_shape(definition: &AppearanceDefinition) -> Result<(), CatalogError> {
    let key = definition.id.as_str();
    if definition.recipe_schema != APPEARANCE_SCHEMA
        || usize::from(definition.recipe_bytes) != APPEARANCE_BYTES
    {
        return Err(invalid(Error::UnsupportedSchema, "recipe_schema", key));
    }
    if definition.body_sliders != BODY_SLIDER_NAMES || definition.face_sliders != FACE_SLIDER_NAMES
    {
        return Err(invalid(Error::InvalidDefinition, "sliders", key));
    }
    let tallest = HEIGHT_MIN_MM + u16::from(SLIDER_MAX) * HEIGHT_STEP_MM;
    if millimetres(&definition.height_m.min) != Some(HEIGHT_MIN_MM)
        || millimetres(&definition.height_m.max) != Some(tallest)
    {
        return Err(invalid(Error::InvalidTuning, "height_m", key));
    }
    Ok(())
}

/// Read only to compare with the recipe's fixed mapping; no float reaches any state.
fn millimetres(metres: &serde_json::Number) -> Option<u16> {
    let millimetres = (metres.as_f64()? * 1000.0).round();
    (0.0..=f64::from(u16::MAX))
        .contains(&millimetres)
        .then_some(millimetres as u16)
}

fn validate_permanence(definition: &AppearanceDefinition) -> Result<(), CatalogError> {
    let rules = &definition.permanence;
    let mut seen = BTreeSet::new();
    for field in rules.permanent.iter().chain(&rules.groomable) {
        if !RECIPE_FIELDS.contains(&field.as_str()) || !seen.insert(field.as_str()) {
            return Err(invalid(
                Error::InvalidReference,
                "permanence",
                &definition.id,
            ));
        }
    }
    Ok(())
}

fn validate_paints(definition: &AppearanceDefinition) -> Result<(), CatalogError> {
    for (index, paint) in definition.paints.iter().enumerate() {
        let valid = match (&paint.pattern, &paint.pigment) {
            (None, None) => index == 0,
            (Some(pattern), Some(pigment)) => index > 0 && valid_key(pattern) && srgb(pigment),
            _ => false,
        };
        if !valid {
            return Err(invalid(Error::InvalidDefinition, "paints", &paint.id));
        }
    }
    Ok(())
}

fn validate_preset(
    preset: &AppearancePreset,
    lists: &[(&'static str, Vec<&str>); 11],
) -> Result<(), CatalogError> {
    let key = preset.id.as_str();
    let named = |index: usize, id: &str| lists[index].1.contains(&id);
    let references = [
        named(0, &preset.face_shape),
        named(1, &preset.skin_tone),
        named(2, &preset.eye_color),
        named(3, &preset.hair_style),
        named(4, &preset.hair_color),
        named(5, &preset.beard_style),
        named(6, &preset.brow_style),
        named(7, &preset.scar),
        named(8, &preset.paint),
        named(9, &preset.tattoo),
        matches!(preset.frame.as_str(), "masculine" | "feminine"),
        preset.legacy_appearance.as_deref().is_none_or(valid_key),
    ];
    if references.contains(&false) {
        return Err(invalid(Error::InvalidReference, "presets", key));
    }
    if !sliders(&preset.body, &BODY_SLIDER_NAMES)
        || !sliders(&preset.face, &FACE_SLIDER_NAMES)
        || preset.wrinkles > SLIDER_MAX
        || preset.freckles > SLIDER_MAX
    {
        return Err(invalid(Error::InvalidTuning, "presets", key));
    }
    Ok(())
}

/// Every named slider exists and sits within 0..=100.
fn sliders(values: &BTreeMap<String, u8>, names: &[&str]) -> bool {
    values
        .iter()
        .all(|(name, value)| names.contains(&name.as_str()) && *value <= SLIDER_MAX)
}

/// `#rrggbb`, lowercase or uppercase hexadecimal.
fn srgb(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value.bytes().skip(1).all(|byte| byte.is_ascii_hexdigit())
}
