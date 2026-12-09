//! AF01 registry contract: the client validates the same schema the factory writes (ART-011).

use tbg_world_client::assets::AssetId;
use tbg_world_client::assets::registry::{
    AssetType, AttachError, MAX_REGISTRY_BYTES, Registry, is_safe_relative_path,
};

const VECTORS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tools/assets/tests/vectors/registry.json"
));
const PUBLISHED: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/registry.json"
));

#[derive(serde::Deserialize)]
struct Vector {
    name: String,
    expect: String,
    text: String,
}

fn id(value: &str) -> AssetId {
    AssetId::parse(value).expect("test IDs are valid")
}

fn vector(name: &str) -> Registry {
    let vectors: Vec<Vector> = serde_json::from_str(VECTORS).expect("vectors are valid JSON");
    let text = &vectors
        .iter()
        .find(|vector| vector.name == name)
        .expect("vector exists")
        .text;
    Registry::parse(text.as_bytes()).expect("vector is valid")
}

#[test]
fn art011_i09_client_and_factory_classify_shared_vectors_alike() {
    let vectors: Vec<Vector> = serde_json::from_str(VECTORS).expect("vectors are valid JSON");
    assert!(vectors.len() >= 20, "the shared vector set shrank");
    for vector in vectors {
        let found = match Registry::parse(vector.text.as_bytes()) {
            Ok(_) => "ok",
            Err(error) => error.class,
        };
        assert_eq!(found, vector.expect, "vector {}", vector.name);
    }
}

#[test]
fn art011_i08_published_registry_loads_and_lists_only_safe_paths() {
    let registry = Registry::parse(PUBLISHED).expect("the committed registry is valid");
    let probe = registry
        .get(&id("fixture_orientation_probe"))
        .expect("orientation probe is published");
    assert_eq!(probe.asset_type, AssetType::Fixture);
    let rig = registry
        .get(&id("fixture_rig_probe"))
        .expect("rig probe is published");
    assert_eq!(rig.animations.get("wave").map(String::as_str), Some("Wave"));
    assert_eq!(
        rig.sockets.get("tip").map(String::as_str),
        Some("socket_tip")
    );
    for asset in registry.ids() {
        for lod in &registry.get(asset).expect("listed asset exists").lods {
            assert!(is_safe_relative_path(&lod.path), "{}", lod.path);
        }
    }
}

#[test]
fn art011_i08_oversized_and_non_ascii_registries_are_rejected_before_parsing() {
    let oversized = vec![b' '; MAX_REGISTRY_BYTES + 1];
    assert_eq!(
        Registry::parse(&oversized).unwrap_err().class,
        "json.too_large"
    );
    assert_eq!(
        Registry::parse("{\"schema_version\": 1, \"é\": 1}".as_bytes())
            .unwrap_err()
            .class,
        "json.malformed"
    );
}

#[test]
fn art011_i10_a_gameplay_definition_resolves_to_its_single_asset() {
    let registry = vector("valid_creature");
    assert_eq!(
        registry.presenting("creature", "forest-creature"),
        Some(&id("raptor_forest"))
    );
    assert_eq!(registry.presenting("mount", "forest-creature"), None);
}

#[test]
fn art008_i02_attachment_requires_a_compatible_rig_and_the_declared_socket() {
    let mut text: serde_json::Value = serde_json::from_str(
        &serde_json::from_str::<Vec<Vector>>(VECTORS)
            .expect("vectors are valid JSON")
            .into_iter()
            .find(|vector| vector.name == "valid_creature")
            .expect("vector exists")
            .text,
    )
    .expect("vector text is JSON");
    let mut saddle = text["assets"]["raptor_forest"].clone();
    for key in ["rig", "animations", "locomotion_mm_per_s", "sockets"] {
        saddle
            .as_object_mut()
            .expect("entry is an object")
            .remove(key);
    }
    saddle["type"] = "equipment".into();
    saddle["definitions"] = serde_json::json!([]);
    saddle["provenance"]["path"] = "equipment/saddle_basic/provenance.json".into();
    saddle["lods"]["lod0"]["path"] = "equipment/saddle_basic/lod0.glb".into();
    saddle["attach"] =
        serde_json::json!({"mode": "socket", "socket": "rider", "rigs": ["theropod_light_v1"]});
    text["assets"]["saddle_basic"] = saddle;
    let registry =
        Registry::parse(text.to_string().as_bytes()).expect("combined registry is valid");
    let (raptor, saddle) = (id("raptor_forest"), id("saddle_basic"));
    assert_eq!(registry.check_attachment(&raptor, "rider", &saddle), Ok(()));
    assert_eq!(
        registry.check_attachment(&raptor, "saddle", &saddle),
        Err(AttachError::WrongSocket)
    );
    assert_eq!(
        registry.check_attachment(&saddle, "rider", &saddle),
        Err(AttachError::IncompatibleRig)
    );
    assert_eq!(
        registry.check_attachment(&raptor, "rider", &raptor),
        Err(AttachError::NotAttachable)
    );
    assert_eq!(
        registry.check_attachment(&raptor, "rider", &id("missing")),
        Err(AttachError::UnknownAsset)
    );
}
