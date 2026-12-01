//! Shared catalog, engine, and player fixtures for `integrity_and_concurrency`.

use std::path::PathBuf;

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::ids::Uuid128;

pub(crate) fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

pub(crate) fn load_catalog() -> BackendCatalog {
    BackendCatalog::load_from_dir(&repo_root().join("content/backend"))
        .expect("declarative backend catalog must load and pass SHA-256 checks")
}

pub(crate) fn new_test_engine() -> BackendEngine {
    BackendEngine::new(1, load_catalog(), AuthConfig::fast_test(), 1_000)
}

pub(crate) fn setup_player(
    engine: &mut BackendEngine,
    username: &str,
    name: &str,
    tokens: i64,
    op_seed: u128,
) -> (u64, u64) {
    let acc = engine
        .accounts
        .register(
            username,
            None,
            "StrongPass!2026",
            AccountRole::Player,
            username,
            1_000,
        )
        .expect("register account");
    let cid = engine
        .create_character(acc, name, "capital")
        .expect("create character");
    if let Some(p) = engine.characters.get_mut(&cid) {
        p.x_cm = 1_200;
        p.z_cm = 800;
    }
    if tokens > 0 {
        engine
            .ledger
            .credit_from_mint(cid, tokens, Uuid128::from_u128(op_seed), "test_seed", 1_000)
            .expect("seed tokens");
    }
    (acc, cid)
}
