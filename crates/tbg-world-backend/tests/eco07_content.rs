//! ECO07 content contract (ADR-0050): the shipped establishments carry the experimental quarry
//! figures, and the catalog refuses an order that pays more than it takes (ECO07-A3), an order
//! for the merchant's own goods, and production that would refill past a stock's maximum.

use std::{
    fs,
    path::{Path, PathBuf},
};
use tbg_world_backend::{
    content::BackendCatalog,
    ids::{hex_encode, sha256_bytes},
};

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/backend")
}

/// A private copy of the bundle with one edit to the quarry, its manifest refreshed.
fn edited(label: &str, edit: impl FnOnce(&mut serde_json::Value)) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tbg-eco07-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy(&shipped(), &dir);
    let path = dir.join("shops/basalt_quarry.json");
    let mut shop: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    edit(&mut shop["shops"][0]["merchant"]);
    fs::write(&path, serde_json::to_vec_pretty(&shop).unwrap()).unwrap();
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
    dir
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

fn refusal(dir: &Path) -> String {
    let result = BackendCatalog::load_from_dir(dir).map(|_| ());
    let _ = fs::remove_dir_all(dir);
    format!(
        "{:?}",
        result.expect_err("the edited bundle must be refused")
    )
}

#[test]
fn eco07_quarry_ships_the_experimental_production_figures() {
    let catalog = BackendCatalog::load_from_dir(&shipped()).unwrap();
    let quarry = catalog.shops["basalt_quarryman"].merchant.as_ref().unwrap();
    let rate = |item: &str| {
        let trade = quarry.trades.iter().find(|t| t.item_id == item).unwrap();
        trade.production.map(|p| (p.per_hour, p.capacity))
    };
    assert_eq!(rate("raw_stone"), Some((120, 600)));
    assert_eq!(rate("flint"), Some((40, 200)));
    assert_eq!(rate("basalt_block"), Some((30, 150)));
    assert_eq!(rate("cut_stone"), Some((20, 100)));
    // The quarry's timber is consumed by its work, never produced.
    assert!(rate("wood").is_some_and(|(per_hour, _)| per_hour < 0));
    assert_eq!(quarry.orders.len(), 3);
}

#[test]
fn eco07_a3_an_order_never_pays_more_than_it_takes() {
    // One iron ingot is worth 18 Tupi Coins; the order pays 15 and may not pay 19.
    let dir = edited("overpay", |m| m["orders"][1]["reward_coins"] = 19.into());
    assert!(refusal(&dir).contains("an overpaying reward of quarry_iron_wedges"));
}

#[test]
fn eco07_an_order_cannot_ask_for_the_merchants_own_goods() {
    let dir = edited("own-goods", |m| {
        m["orders"][1]["request"]["item_id"] = "raw_stone".into();
        m["orders"][1]["reward_coins"] = 1.into();
    });
    assert!(refusal(&dir).contains("request of quarry_iron_wedges"));
}

#[test]
fn eco07_production_never_refills_past_the_stock_maximum() {
    // Raw stone holds at most 900; production may only refill up to that.
    let dir = edited("capacity", |m| {
        m["trades"][0]["production"]["capacity"] = 901.into();
    });
    assert!(refusal(&dir).contains("production of trade_raw_stone"));
}
