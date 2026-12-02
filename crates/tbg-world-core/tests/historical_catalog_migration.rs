//! A pre-aim catalog keeps its released digest while the offline migrator binds the old world.

use std::{fs, path::Path};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tbg_world_core::content::{Catalog, CatalogErrorClass, ContentFile};

#[test]
fn only_the_historical_migrator_accepts_a_missing_rider_arc() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let raw_manifest = fs::read(root.join("catalog.json")).unwrap();
    let paths = Catalog::all_definition_paths(&raw_manifest).unwrap();
    let mut definitions: Vec<_> = paths
        .iter()
        .map(|p| fs::read(root.join(p)).unwrap())
        .collect();
    let index = paths
        .iter()
        .position(|p| p == "mounts/starter-mount.json")
        .unwrap();
    let mut definition: Value = serde_json::from_slice(&definitions[index]).unwrap();
    definition["rider"]
        .as_object_mut()
        .unwrap()
        .remove("mounted_aim_rear_permille")
        .unwrap();
    definitions[index] = serde_json::to_vec(&definition).unwrap();
    let files: Vec<_> = paths
        .iter()
        .zip(&definitions)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect();
    let mut manifest: Value = serde_json::from_slice(&raw_manifest).unwrap();

    // Integrity is checked against the released file, before interpreting its old schema.
    assert_eq!(
        Catalog::load_for_migration(&raw_manifest, &files)
            .unwrap_err()
            .class,
        CatalogErrorClass::HashMismatch
    );
    manifest["entries"][index]["sha256"] =
        format!("{:x}", Sha256::digest(&definitions[index])).into();
    for revision in [7, 8, 9] {
        manifest["revision"] = revision.into();
        let raw = serde_json::to_vec(&manifest).unwrap();
        assert!(
            Catalog::load(&raw, &files).is_err(),
            "live revision {revision}"
        );
        let migrated = Catalog::load_for_migration(&raw, &files);
        if revision == 7 {
            let expected: [u8; 32] = Sha256::digest(&raw).into();
            assert_eq!(migrated.unwrap().digest(), expected);
        } else {
            assert!(migrated.is_err(), "offline revision {revision}");
        }
    }
}
