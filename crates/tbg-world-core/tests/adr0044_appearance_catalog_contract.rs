//! ADR-0044 contract: the appearance catalog is a checked catalog kind from revision 17 on, and its
//! option counts are the limits every stored or received recipe is validated against.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tbg_world_core::content::{
    APPEARANCE_REVISION, Catalog, CatalogError, CatalogErrorClass, SHIPPED_DEFINITIONS,
    SHIPPED_MANIFEST,
};
use tbg_world_core::{AppearanceError, AppearanceLimits, CharacterAppearance};

const PATH: &str = "appearance/catalog.json";

fn manifest() -> Value {
    serde_json::from_slice(SHIPPED_MANIFEST).unwrap()
}

fn shipped_definition() -> Value {
    let file = SHIPPED_DEFINITIONS.iter().find(|f| f.path == PATH).unwrap();
    serde_json::from_slice(file.bytes).unwrap()
}

/// Loads the shipped bundle with an edited appearance catalog and a matching manifest digest.
fn load_changed(edit: impl FnOnce(&mut Value)) -> Result<Catalog, CatalogError> {
    let mut definition = shipped_definition();
    edit(&mut definition);
    let bytes = serde_json::to_vec(&definition).unwrap();
    let mut files = SHIPPED_DEFINITIONS.to_vec();
    files.iter_mut().find(|f| f.path == PATH).unwrap().bytes = &bytes;
    let mut catalog = manifest();
    let entry = catalog["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["path"] == PATH)
        .unwrap();
    entry["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
    Catalog::load(&serde_json::to_vec(&catalog).unwrap(), &files)
}

fn class(result: Result<Catalog, CatalogError>) -> CatalogErrorClass {
    result
        .expect_err("the edited catalog must be refused")
        .class
}

#[test]
fn adr0044_shipped_catalog_publishes_the_recipe_limits() {
    let catalog = Catalog::shipped().unwrap();
    assert!(catalog.revision() >= APPEARANCE_REVISION);
    let appearance = catalog.appearance().expect("revision 17 ships the creator");
    let limits = appearance.limits();
    assert_eq!(
        limits,
        AppearanceLimits {
            presets: 6,
            face_shapes: 12,
            skin_tones: 16,
            eye_colors: 10,
            hair_styles: 24,
            hair_colors: 12,
            beard_styles: 12,
            brow_styles: 8,
            scars: 13,
            paints: 17,
            tattoos: 13,
        }
    );
    // The largest identifier of every list is accepted, one past it is not.
    let mut recipe = CharacterAppearance {
        preset: limits.presets - 1,
        face_shape: limits.face_shapes - 1,
        skin_tone: limits.skin_tones - 1,
        tattoo: limits.tattoos - 1,
        ..CharacterAppearance::default()
    };
    assert_eq!(
        CharacterAppearance::from_hex(&recipe.to_hex(), &limits),
        Ok(recipe)
    );
    recipe.skin_tone = limits.skin_tones;
    assert_eq!(
        CharacterAppearance::parse(&recipe.encode(), &limits),
        Err(AppearanceError::Identifier(36))
    );
    // The creator catalog never becomes a public C007 row.
    for content_ref in 1..=catalog.public_definition_count() {
        let id = catalog.definition_id(content_ref).unwrap();
        assert_ne!(id.key, "appearance");
    }
}

#[test]
fn adr0044_catalog_rejects_duplicate_ids_bad_colours_and_paints() {
    assert_eq!(
        class(load_changed(
            |c| c["skin_tones"][1]["id"] = c["skin_tones"][0]["id"].clone()
        )),
        CatalogErrorClass::DuplicateDefinition
    );
    assert_eq!(
        class(load_changed(
            |c| c["eye_colors"][0]["srgb"] = json!("#12345")
        )),
        CatalogErrorClass::InvalidDefinition
    );
    assert_eq!(
        class(load_changed(
            |c| c["hair_colors"][0]["srgb"] = json!("#12345g")
        )),
        CatalogErrorClass::InvalidDefinition
    );
    // A paint is a pattern with its pigment; only `none` has neither.
    let unpigmented = load_changed(|c| {
        c["paints"][1].as_object_mut().unwrap().remove("pigment");
    });
    assert_eq!(class(unpigmented), CatalogErrorClass::InvalidDefinition);
    let painted_none = load_changed(|c| {
        c["paints"][0]["pattern"] = json!("river_line");
        c["paints"][0]["pigment"] = json!("#000000");
    });
    assert_eq!(class(painted_none), CatalogErrorClass::InvalidDefinition);
    assert_eq!(
        class(load_changed(|c| c["paints"][2]["pigment"] = json!("red"))),
        CatalogErrorClass::InvalidDefinition
    );
    // Index 0 of an optional feature is its absence.
    assert_eq!(
        class(load_changed(|c| c["scars"][0]["id"] = json!("cheek_mark"))),
        CatalogErrorClass::InvalidDefinition
    );
    // Every list is non-empty and fits one recipe byte.
    assert_eq!(
        class(load_changed(|c| c["brow_styles"] = json!([]))),
        CatalogErrorClass::InvalidTopology
    );
    let crowded = load_changed(|c| {
        let tones: Vec<Value> = (0..256)
            .map(|n| json!({"id":format!("tone_{n}"),"name":{"pt-BR":"T","en-US":"T"},"srgb":"#808080"}))
            .collect();
        c["skin_tones"] = json!(tones);
    });
    assert_eq!(class(crowded), CatalogErrorClass::InvalidJson);
}

#[test]
fn adr0044_catalog_rejects_unknown_sliders_and_preset_references() {
    assert_eq!(
        class(load_changed(
            |c| c["face_shapes"][1]["face"]["snout"] = json!(50)
        )),
        CatalogErrorClass::InvalidReference
    );
    assert_eq!(
        class(load_changed(
            |c| c["face_shapes"][1]["face"]["jaw"] = json!(101)
        )),
        CatalogErrorClass::InvalidReference
    );
    assert_eq!(
        class(load_changed(
            |c| c["presets"][0]["skin_tone"] = json!("missing")
        )),
        CatalogErrorClass::InvalidReference
    );
    assert_eq!(
        class(load_changed(|c| c["presets"][0]["frame"] = json!("other"))),
        CatalogErrorClass::InvalidReference
    );
    assert_eq!(
        class(load_changed(
            |c| c["presets"][0]["body"]["wingspan"] = json!(50)
        )),
        CatalogErrorClass::InvalidTuning
    );
    assert_eq!(
        class(load_changed(|c| c["presets"][0]["wrinkles"] = json!(101))),
        CatalogErrorClass::InvalidTuning
    );
    // The catalog must describe the recipe this build encodes.
    assert_eq!(
        class(load_changed(|c| c["body_sliders"][0] = json!("stature"))),
        CatalogErrorClass::InvalidDefinition
    );
    assert_eq!(
        class(load_changed(|c| c["recipe_bytes"] = json!(64))),
        CatalogErrorClass::UnsupportedSchema
    );
    assert_eq!(
        class(load_changed(|c| c["height_m"]["max"] = json!(2.1))),
        CatalogErrorClass::InvalidTuning
    );
    assert_eq!(
        class(load_changed(
            |c| c["permanence"]["groomable"][0] = json!("frame")
        )),
        CatalogErrorClass::InvalidReference
    );
}

#[test]
fn adr0044_revision_17_requires_the_catalog_and_older_revisions_bind_without_it() {
    let mut catalog = manifest();
    catalog["entries"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["path"] != PATH);
    let files: Vec<_> = SHIPPED_DEFINITIONS
        .iter()
        .copied()
        .filter(|f| f.path != PATH)
        .collect();
    let bytes = serde_json::to_vec(&catalog).unwrap();
    assert_eq!(
        Catalog::load(&bytes, &files).unwrap_err().class,
        CatalogErrorClass::InvalidTopology
    );
    catalog["revision"] = json!(APPEARANCE_REVISION - 1);
    let historical = Catalog::load(&serde_json::to_vec(&catalog).unwrap(), &files).unwrap();
    assert!(historical.appearance().is_none());
}
