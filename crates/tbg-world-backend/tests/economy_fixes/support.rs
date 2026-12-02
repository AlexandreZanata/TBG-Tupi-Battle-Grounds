//! Shared catalog, character, item-grant, and slot-filling fixtures for `economy_fixes`.

//! an effect, and reconciliation stays green throughout.

use std::path::PathBuf;

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::ids::Uuid128;

pub(crate) fn catalog() -> BackendCatalog {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    BackendCatalog::load_from_dir(&root).expect("backend catalog loads")
}

pub(crate) fn engine() -> BackendEngine {
    BackendEngine::new(1, catalog(), AuthConfig::fast_test(), 1_000)
}

pub(crate) fn player(
    engine: &mut BackendEngine,
    name: &str,
    tokens: i64,
    seed: u128,
) -> (u64, u64) {
    let account = engine
        .accounts
        .register(
            name,
            None,
            "StrongPass!2026",
            AccountRole::Player,
            name,
            1_000,
        )
        .unwrap();
    let character = engine.create_character(account, name, "capital").unwrap();
    if let Some(profile) = engine.characters.get_mut(&character) {
        profile.x_cm = 1_200;
        profile.z_cm = 800;
    }
    if tokens > 0 {
        engine
            .ledger
            .credit_from_mint(character, tokens, Uuid128::from_u128(seed), "seed", 1_000)
            .unwrap();
    }
    (account, character)
}

/// Mint one unique item straight into a character's inventory.
pub(crate) fn grant(engine: &mut BackendEngine, character: u64, item: &str, seed: u128) -> Uuid128 {
    let cat = engine.catalog().clone();
    let inventory = engine.inventories.get_mut(&character).unwrap();
    let before: Vec<_> = inventory
        .slots
        .values()
        .filter_map(|s| s.instance_id)
        .collect();
    inventory
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            item,
            1,
            Uuid128::from_u128(seed),
            "grant",
            1_000,
        )
        .unwrap();
    inventory
        .slots
        .values()
        .filter_map(|s| s.instance_id)
        .find(|id| !before.contains(id))
        .expect("a new instance in the inventory")
}

/// Fill every free inventory slot with unique items.
pub(crate) fn fill_slots(engine: &mut BackendEngine, character: u64, seed: u128) {
    let mut n = 0;
    while engine.inventories[&character].free_slot_index().is_some() {
        grant(engine, character, "frontier_weapon", seed + n);
        n += 1;
    }
}

/// Fill the pending box too (deliveries spill there once slots are full).
pub(crate) fn fill_pending(engine: &mut BackendEngine, character: u64, seed: u128) {
    let cat = engine.catalog().clone();
    let inventory = engine.inventories.get_mut(&character).unwrap();
    let mut n = 0;
    while inventory.can_fit_pending(1) {
        inventory
            .deliver_reward_item(
                &cat,
                &mut engine.items,
                "frontier_weapon",
                1,
                Uuid128::from_u128(seed + n),
                "fill",
                1_000,
            )
            .unwrap();
        n += 1;
    }
}
