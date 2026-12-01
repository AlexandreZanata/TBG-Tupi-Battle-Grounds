//! Backend migrations 1004/1005 on a real throwaway PostgreSQL (BE022, audit).
//!
//! Run under `scripts/origins-db-fixture.sh`, which exports the guarded
//! fixture URLs. The order matters, so it is one scenario: the backend
//! refuses a database without the preview schema, applies on top of it,
//! re-runs as a no-op, leaves the preview migrator working, and refuses a
//! recorded checksum that no longer matches its SQL.

use std::{env, path::PathBuf};

use tbg_world_backend::{error::BackendError, persistence::apply_backend_migrations};
use tbg_world_server::{
    load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
};
use tokio_postgres::{Client, NoTls};

fn migrator_url() -> String {
    let url = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL")
        .unwrap_or_else(|_| panic!("Set TBG_ORIGINS_TEST_MIGRATOR_URL (origins-db-fixture.sh)"));
    // The server's guard refuses anything but a loopback test database.
    DatabaseConfig::parse_test(&url, DatabasePurpose::Migrate)
        .unwrap_or_else(|_| panic!("Unsafe backend migration fixture database"));
    url
}

async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls)
        .await
        .unwrap_or_else(|_| panic!("fixture connection failed"));
    tokio::spawn(connection);
    client
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backend_migrations_apply_once_on_the_preview_schema_and_refuse_drift() {
    let url = migrator_url();
    let mut client = connect(&url).await;

    let refused = apply_backend_migrations(&mut client).await;
    assert!(
        matches!(refused, Err(BackendError::DeploymentRejected(_))),
        "backend migrations need server versions 1..3 first: {refused:?}"
    );

    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = load_catalog(&content).unwrap();
    let config = DatabaseConfig::parse_test(&url, DatabasePurpose::Migrate).unwrap();
    Database::migrate(&config, &catalog).await.unwrap();

    assert_eq!(
        apply_backend_migrations(&mut client).await.unwrap(),
        vec![1004, 1005]
    );
    assert!(
        apply_backend_migrations(&mut client)
            .await
            .unwrap()
            .is_empty()
    );
    // The preview migrator still accepts the database the backend extended.
    Database::migrate(&config, &catalog).await.unwrap();

    client
        .execute(
            "UPDATE tbg_origins.backend_schema_migrations
             SET checksum = decode(repeat('00', 32), 'hex') WHERE version = 1005",
            &[],
        )
        .await
        .unwrap();
    let drift = apply_backend_migrations(&mut client).await;
    assert!(
        matches!(&drift, Err(BackendError::DeploymentRejected(m)) if m.contains("checksum drift")),
        "a changed migration is refused: {drift:?}"
    );
}
