//! Shared disposable PostgreSQL fixture bootstrap for `be25_persistence_pg`.

use std::{env, path::PathBuf, time::Duration};

use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::ids::{CharacterId, Uuid128};
use tbg_world_backend::persistence::apply_backend_migrations;
use tbg_world_backend::pg_store::{
    PgBackendStore, PgPoolConfig, accounts::*, begin_guarded_tx, open_client,
    wallet::sync_catalog_definitions_migrator,
};
use tbg_world_server::{
    load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
};
use tokio::sync::OnceCell;

static INIT: OnceCell<(String, String, BackendCatalog)> = OnceCell::const_new();

pub const TEST_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g";

pub async fn fixture() -> (&'static str, &'static str, &'static BackendCatalog) {
    let (mig, run, cat) = INIT
        .get_or_init(|| async {
            let mig_url = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").expect(
                "Set TBG_ORIGINS_TEST_MIGRATOR_URL (run under scripts/origins-db-fixture.sh)",
            );
            let run_url = env::var("TBG_ORIGINS_TEST_RUNTIME_URL").expect(
                "Set TBG_ORIGINS_TEST_RUNTIME_URL (run under scripts/origins-db-fixture.sh)",
            );
            let mig_cfg = DatabaseConfig::parse_test(&mig_url, DatabasePurpose::Migrate).unwrap();
            let _run_cfg = DatabaseConfig::parse_test(&run_url, DatabasePurpose::Runtime).unwrap();

            let world_content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
            let world_catalog = load_catalog(&world_content).unwrap();
            Database::migrate(&mig_cfg, &world_catalog).await.unwrap();

            let mut mig_client = open_client(&mig_url, Duration::from_secs(5)).await.unwrap();
            apply_backend_migrations(&mut mig_client).await.unwrap();

            let backend_root =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
            let backend_catalog = BackendCatalog::load_from_dir(&backend_root).unwrap();
            let tx = begin_guarded_tx(&mut mig_client).await.unwrap();
            sync_catalog_definitions_migrator(&tx, &backend_catalog, "fixture_migrator")
                .await
                .unwrap();
            tx.commit().await.unwrap();

            (mig_url, run_url, backend_catalog)
        })
        .await;
    (mig.as_str(), run.as_str(), cat)
}

pub async fn runtime_store() -> PgBackendStore {
    let (_, run_url, _) = fixture().await;
    PgBackendStore::connect(PgPoolConfig::new(run_url, 1).with_max_size(16))
        .await
        .unwrap()
}

pub async fn create_funded_character(
    store: &PgBackendStore,
    username: &str,
    display_name: &str,
    tokens: i64,
    now_ms: u64,
) -> (u64, CharacterId) {
    let mut conn = store.acquire().await.unwrap();
    let tx = begin_guarded_tx(conn.client_mut()).await.unwrap();
    let acc = insert_account(&tx, username, None, TEST_HASH)
        .await
        .unwrap();
    let ch = create_character_tx(
        &tx,
        1,
        acc,
        display_name,
        "capital",
        "starter-mount",
        "raptor_forest",
        Uuid128::random_v4().unwrap(),
        now_ms,
    )
    .await
    .unwrap();
    if tokens > 0 {
        tbg_world_backend::pg_store::wallet::credit_from_mint_tx(
            &tx,
            1,
            ch,
            tokens,
            "test_seed",
            "system_seed",
            Uuid128::random_v4().unwrap(),
            now_ms,
        )
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
    (acc, ch)
}
