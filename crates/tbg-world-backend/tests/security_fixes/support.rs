//! Shared engine and player fixtures for `security_fixes`.

//! lifetimes, the maintenance sweep) and secrets never print.

use std::path::PathBuf;

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::ids::Uuid128;

pub(crate) fn engine() -> BackendEngine {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    let catalog = BackendCatalog::load_from_dir(&root).expect("backend catalog loads");
    BackendEngine::new(1, catalog, AuthConfig::fast_test(), 1_000)
}

pub(crate) fn player(engine: &mut BackendEngine, name: &str, tokens: i64) -> (u64, u64) {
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
            .credit_from_mint(
                character,
                tokens,
                Uuid128::random_v4().unwrap(),
                "seed",
                1_000,
            )
            .unwrap();
    }
    (account, character)
}
