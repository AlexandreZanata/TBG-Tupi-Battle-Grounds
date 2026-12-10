//! ADR-0052 ranch content contract: the shipped Grand Frontier Ranch stocks only families with
//! mount support at the owner's base prices, values its feed bundle exactly at the best
//! merchant buy price, and the catalog refuses a bundle that would undercut coins, a family
//! restocking too fast, and an enabled buyback.

use std::{
    fs,
    path::{Path, PathBuf},
};
use tbg_world_backend::{
    content::{BackendCatalog, FamilyStatus, Payment},
    ids::{hex_encode, sha256_bytes},
};

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/backend")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A private copy of the bundle with one edit to the ranch, its manifest refreshed.
fn refused(label: &str, edit: impl FnOnce(&mut serde_json::Value)) -> bool {
    let dir = std::env::temp_dir().join(format!("tbg-adr0052-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy(&shipped(), &dir);
    let path = dir.join("ranch/grand_ranch.json");
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    edit(&mut doc["ranches"][0]);
    fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    let manifest_path = dir.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    for file in manifest["files"].as_array_mut().unwrap() {
        let bytes = fs::read(dir.join(file["path"].as_str().unwrap())).unwrap();
        file["bytes"] = serde_json::json!(bytes.len());
        file["sha256"] = serde_json::json!(hex_encode(&sha256_bytes(&bytes)));
    }
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let result = BackendCatalog::load_from_dir(&dir);
    let _ = fs::remove_dir_all(&dir);
    result.is_err()
}

#[test]
fn adr0052_the_ranch_ships_owner_prices_and_a_fairly_valued_bundle() {
    let catalog = BackendCatalog::load_from_dir(&shipped()).unwrap();
    let ranch = &catalog.ranches["grand_ranch"];
    let open: Vec<(&str, i64)> = ranch
        .families
        .iter()
        .filter(|f| f.status == FamilyStatus::Open)
        .map(|f| (f.family.as_str(), f.base_price))
        .collect();
    assert_eq!(
        open,
        vec![
            ("raptor", 300),
            ("carnotaurus", 550),
            ("ankylosaurus", 650),
            ("parasaurolophus", 300),
            ("triceratops", 300),
            ("tyrannosaurus", 1_500),
            ("brontosaurus", 1_800),
        ]
    );
    for key in ["tyrannosaurus", "brontosaurus"] {
        let family = ranch.family(key).unwrap();
        assert_eq!(
            (family.coats.len(), family.capacity, family.initial),
            (3, 2, 1)
        );
        assert!(!family.saddle_included);
        for rarity in 0..5 {
            for level in 1..=3 {
                let price = ranch.price(family, rarity, level);
                for payment in [Payment::Materials, Payment::Mixed] {
                    let cost = ranch.cost(price, payment);
                    assert!(cost.coins + i64::from(cost.units) * ranch.unit_value() >= price);
                }
            }
        }
    }
    // Each bundle item is worth exactly what Davi pays for it.
    let davi = catalog.shops["resource_trader"].merchant.as_ref().unwrap();
    for item in &ranch.bundle {
        let trade = davi
            .trades
            .iter()
            .find(|t| t.item_id == item.item_id)
            .unwrap();
        assert_eq!(
            trade.merchant_buy_price,
            Some(item.value),
            "{}",
            item.item_id
        );
    }
    assert_eq!(ranch.cost(450, Payment::Materials).units, 15);
}

#[test]
fn adr0052_the_catalog_refuses_cheap_bundles_fast_restock_and_live_buyback() {
    assert!(refused("cheap", |r| r["bundle"][0]["value"] = serde_json::json!(5)));
    assert!(refused("fast", |r| r["families"][0]["restock_seconds"] =
        serde_json::json!(60)));
    assert!(refused("duplicate", |r| {
        r["families"][1]["family"] = r["families"][0]["family"].clone();
    }));
    assert!(refused("buyback", |r| r["buyback"]["enabled"] =
        serde_json::json!(true)));
    assert!(refused(
        "stocked-prepared",
        |r| r["families"][3]["status"] = serde_json::json!("prepared")
    ));
}
