//! Shared account service and engine fixtures for `account_security`.

//! the password, recovery throttling, email rules and redacted Debug.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tbg_world_backend::accounts::{AccountRole, AccountService, AuthConfig};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::engine::BackendEngine;

pub(crate) const PASSWORD: &str = "StrongPass!2026";

pub(crate) fn service() -> AccountService {
    AccountService::new(AuthConfig::fast_test())
}

pub(crate) fn registered(name: &str) -> (AccountService, u64) {
    let mut accounts = service();
    let id = accounts
        .register(name, None, PASSWORD, AccountRole::Player, "ip0", 1_000)
        .unwrap();
    (accounts, id)
}

pub(crate) fn shared_engine(config: AuthConfig) -> Arc<Mutex<BackendEngine>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    let catalog = BackendCatalog::load_from_dir(&root).expect("catalog loads");
    Arc::new(Mutex::new(BackendEngine::new(1, catalog, config, 1_000)))
}
