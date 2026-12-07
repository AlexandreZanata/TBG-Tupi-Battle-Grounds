//! A release rolls out by migrating with the new binary against the previous content bundle
//! before rebinding the catalog, so a bundle from before Chronicles must still load (`ADR-0067`).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::ids::{hex_encode, sha256_bytes};

/// The two pre-Chronicles sample quests, in the shape the previous release shipped.
const LEGACY_QUESTS: &str = r#"{
  "quests": [
    {"id": "quest_first_hunt", "name": "First Hunt", "description": "Hunt a capybara.",
     "objectives": [{"kind": "kill", "target": "capybara", "count": 1}]}
  ]
}
"#;

fn shipped() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The shipped bundle with its quests replaced by one legacy file under a manifest at `revision`.
fn bundle_with_legacy_quests(name: &str, revision: u32) -> PathBuf {
    let root = std::env::temp_dir().join(format!("tbg-bundle-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    copy_tree(&shipped(), &root);
    fs::remove_dir_all(root.join("quests")).unwrap();
    fs::create_dir_all(root.join("quests")).unwrap();
    fs::write(root.join("quests/starter_quests.json"), LEGACY_QUESTS).unwrap();

    let mut manifest: Value =
        serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let files = manifest["files"].as_array_mut().unwrap();
    files.retain(|f| !f["path"].as_str().unwrap().starts_with("quests/"));
    files.push(json!({
        "path": "quests/starter_quests.json",
        "bytes": LEGACY_QUESTS.len(),
        "sha256": hex_encode(&sha256_bytes(LEGACY_QUESTS.as_bytes())),
    }));
    manifest["revision"] = json!(revision);
    fs::write(
        root.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    root
}

#[test]
fn a_bundle_before_chronicles_loads_with_no_quests() {
    let root = bundle_with_legacy_quests("previous", 15);
    let catalog = BackendCatalog::load_from_dir(&root).expect("the previous bundle loads");
    assert!(catalog.quests.is_empty());
    assert!(!catalog.items.is_empty() && !catalog.shops.is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_current_bundle_still_rejects_the_old_quest_shape() {
    let root = bundle_with_legacy_quests("current", 16);
    let error = BackendCatalog::load_from_dir(&root).expect_err("the old shape is refused");
    assert!(
        format!("{error:?}").contains("starter_quests.json"),
        "{error:?}"
    );
    let _ = fs::remove_dir_all(&root);
}
