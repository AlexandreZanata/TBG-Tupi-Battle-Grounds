//! Real PostgreSQL upgrade and isolation evidence for the P08 review prerequisites.

use std::{env, time::Duration};

use sha2::{Digest, Sha256};
use tbg_world_core::{
    Position,
    content::{Catalog, SHIPPED_DEFINITIONS, SHIPPED_MANIFEST},
};
use tbg_world_server::persistence::{
    Checkpoint, Database, DatabaseConfig, DatabasePurpose, StorageError,
};
use tokio::time::{sleep, timeout};
use tokio_postgres::{Client, NoTls};

const DEADLINE: Duration = Duration::from_secs(4);
const V1: &str = include_str!("../../../migrations/0001-foundation.sql");

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c014_c015_c018_upgrade_rebind_and_recover_from_a_single_rejected_write() {
    let migrator_url = fixture_url("TBG_ORIGINS_TEST_MIGRATOR_URL");
    let runtime_url = fixture_url("TBG_ORIGINS_TEST_RUNTIME_URL");
    let migrator = fixture_config(&migrator_url, DatabasePurpose::Migrate);
    let runtime = fixture_config(&runtime_url, DatabasePurpose::Runtime);
    let baseline = predecessor_catalog();
    let replacement = Catalog::shipped().unwrap();
    let sql = connect(&migrator_url).await;
    let existing = install_v1(&sql, &baseline).await;

    assert!(matches!(
        Database::open(&runtime, &baseline).await,
        Err(StorageError::Incompatible)
    ));
    await_idle_migration_lock(&sql).await;
    Database::migrate(&migrator, &baseline).await.unwrap();
    Database::migrate(&migrator, &baseline).await.unwrap();
    check_migration_history(&sql).await;
    check_runtime_grants(&sql).await;
    assert_eq!(location(&sql, existing).await, (1, 180, 0, 4));
    sql.batch_execute(
        "INSERT INTO tbg_origins.schema_migrations VALUES (7, decode(repeat('00',32), 'hex'))",
    )
    .await
    .unwrap();
    assert_eq!(
        Database::migrate(&migrator, &baseline).await,
        Err(StorageError::Incompatible)
    );
    sql.batch_execute("DELETE FROM tbg_origins.schema_migrations WHERE version = 7")
        .await
        .unwrap();

    let authority = Database::open_authority(&runtime, &baseline).await.unwrap();
    assert_eq!(
        Database::rebind_catalog(&migrator, baseline.digest(), &replacement).await,
        Err(StorageError::Busy),
    );
    check_checkpoint_isolation(&sql, &authority).await;
    let mut closed = authority.authority_closed().unwrap();
    drop(authority);
    timeout(DEADLINE, closed.wait_for(|closed| *closed))
        .await
        .unwrap()
        .unwrap();
    await_idle_migration_lock(&sql).await;

    assert_eq!(
        Database::rebind_catalog(&migrator, replacement.digest(), &replacement).await,
        Err(StorageError::Incompatible),
    );
    sql.execute(
        "UPDATE tbg_origins.character_locations SET x_cm = 100000 WHERE character_id = $1",
        &[&existing],
    )
    .await
    .unwrap();
    assert_eq!(
        Database::rebind_catalog(&migrator, baseline.digest(), &replacement).await,
        Err(StorageError::InvalidPlacement),
    );
    assert_eq!(stored_catalog(&sql).await, baseline.digest());
    sql.execute(
        "UPDATE tbg_origins.character_locations SET x_cm = 180 WHERE character_id = $1",
        &[&existing],
    )
    .await
    .unwrap();
    Database::rebind_catalog(&migrator, baseline.digest(), &replacement)
        .await
        .unwrap();
    assert_eq!(stored_catalog(&sql).await, replacement.digest());
    let rows = sql.query("SELECT region_id, region_content_id FROM tbg_origins.regions WHERE world_id = 1 ORDER BY region_id", &[]).await.unwrap();
    let stored: Vec<_> = rows
        .iter()
        .map(|row| (row.get::<_, i64>(0), row.get::<_, String>(1)))
        .collect();
    assert_eq!(
        stored,
        replacement
            .ordered_regions()
            .iter()
            .enumerate()
            .map(|(i, region)| (i as i64 + 1, region.key().to_owned()))
            .collect::<Vec<_>>()
    );
    assert_eq!(location(&sql, existing).await, (1, 180, 0, 4));
    check_migration_history(&sql).await;
    assert!(matches!(
        Database::open(&runtime, &baseline).await,
        Err(StorageError::Incompatible)
    ));
    assert!(Database::open(&runtime, &replacement).await.is_ok());
}

fn fixture_url(variable: &str) -> String {
    env::var(variable).unwrap_or_else(|_| panic!("missing fixture variable {variable}"))
}

fn fixture_config(url: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(url, purpose).unwrap_or_else(|_| panic!("unsafe database fixture"))
}

async fn connect(url: &str) -> Client {
    let (client, connection) = timeout(DEADLINE, tokio_postgres::connect(url, NoTls))
        .await
        .expect("fixture SQL connection deadline")
        .unwrap_or_else(|_| panic!("fixture SQL connection failed"));
    tokio::spawn(connection);
    client
}

/// Recreate a two-sector predecessor, including its original disconnected forest gate.
fn predecessor_catalog() -> Catalog {
    let mut manifest: serde_json::Value = serde_json::from_slice(SHIPPED_MANIFEST).unwrap();
    manifest["revision"] = 10.into();
    let entries = manifest["entries"].as_array_mut().unwrap();
    entries.retain(|entry| {
        !matches!(
            entry["id"].as_str(),
            Some("river-basin" | "ancient-highlands")
        )
    });
    let mut files: Vec<_> = SHIPPED_DEFINITIONS
        .iter()
        .copied()
        .filter(|file| entries.iter().any(|entry| entry["path"] == file.path))
        .collect();
    let source = files
        .iter_mut()
        .find(|file| file.path == "regions/outer-forest.json")
        .unwrap();
    let mut forest: serde_json::Value = serde_json::from_slice(source.bytes).unwrap();
    forest["passages"]
        .as_array_mut()
        .unwrap()
        .retain(|p| p["destination_region"] == "capital");
    let bytes = serde_json::to_vec(&forest).unwrap();
    entries
        .iter_mut()
        .find(|entry| entry["path"] == source.path)
        .unwrap()["sha256"] = format!("{:x}", Sha256::digest(&bytes)).into();
    source.bytes = &bytes;
    Catalog::load(&serde_json::to_vec(&manifest).unwrap(), &files).unwrap()
}

async fn install_v1(sql: &Client, catalog: &Catalog) -> i64 {
    sql.batch_execute(V1).await.unwrap();
    let checksum = Sha256::digest(V1.as_bytes());
    sql.batch_execute("INSERT INTO tbg_origins.application VALUES (true, 'TBG-ORIGINS')")
        .await
        .unwrap();
    sql.execute(
        "INSERT INTO tbg_origins.schema_migrations VALUES (1, $1)",
        &[&&checksum[..]],
    )
    .await
    .unwrap();
    sql.execute(
        "INSERT INTO tbg_origins.worlds VALUES (1, $1)",
        &[&&catalog.digest()[..]],
    )
    .await
    .unwrap();
    sql.batch_execute(
        "INSERT INTO tbg_origins.regions VALUES (1, 1, 'capital'), (1, 2, 'outer-forest')",
    )
    .await
    .unwrap();
    let character = sql
        .query_one(
            "INSERT INTO tbg_origins.characters(world_id, mount_content_id)
         VALUES (1, 'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    sql.execute(
        "INSERT INTO tbg_origins.character_locations
         VALUES (1, $1, 1, 180, 0, 4, DEFAULT)",
        &[&character],
    )
    .await
    .unwrap();
    sql.execute(
        "INSERT INTO tbg_origins.character_balances VALUES (1, $1, 'reward_token', 0, 1)",
        &[&character],
    )
    .await
    .unwrap();
    character
}

async fn check_migration_history(sql: &Client) {
    let rows = sql
        .query(
            "SELECT version, checksum FROM tbg_origins.schema_migrations ORDER BY version",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| row.get::<_, i32>(0))
            .collect::<Vec<_>>(),
        // Progression, verified accounts, signup appearance and private barter are durable.
        [1, 2, 3, 4, 5, 6]
    );
    assert_eq!(
        rows[0].get::<_, &[u8]>(1),
        &Sha256::digest(V1.as_bytes())[..]
    );
}

async fn check_runtime_grants(sql: &Client) {
    let row = sql.query_one(
        "SELECT
            has_column_privilege('tbg_origins_runtime', 'tbg_origins.character_locations', 'region_id', 'UPDATE'),
            has_column_privilege('tbg_origins_runtime', 'tbg_origins.character_balances', 'balance', 'UPDATE'),
            has_column_privilege('tbg_origins_runtime', 'tbg_origins.transfer_receipts', 'transfer_id', 'INSERT'),
            has_column_privilege('tbg_origins_runtime', 'tbg_origins.reward_receipts', 'result_balance', 'INSERT'),
            has_any_column_privilege('tbg_origins_runtime', 'tbg_origins.transfer_receipts', 'UPDATE'),
            has_any_column_privilege('tbg_origins_runtime', 'tbg_origins.reward_receipts', 'UPDATE'),
            has_table_privilege('tbg_origins_runtime', 'tbg_origins.reward_receipts', 'DELETE')",
        &[],
    ).await.unwrap();
    assert_eq!(
        std::array::from_fn::<_, 7, _>(|i| row.get::<_, bool>(i)),
        [true, true, true, true, false, false, false,]
    );
}

async fn check_checkpoint_isolation(sql: &Client, authority: &Database) {
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    let original = authority
        .issue_credential(&token, Duration::from_secs(60))
        .await
        .unwrap();
    let sample = Checkpoint {
        world: original.world,
        character: original.character,
        region: original.region,
        expected_revision: original.revision,
        position: Position::new(300, 0),
    };
    sql.batch_execute(
        "REVOKE UPDATE (x_cm) ON tbg_origins.character_locations FROM tbg_origins_runtime",
    )
    .await
    .unwrap();
    let failed = authority.try_checkpoint(sample).unwrap().await.unwrap();
    sql.batch_execute(
        "GRANT UPDATE (x_cm) ON tbg_origins.character_locations TO tbg_origins_runtime",
    )
    .await
    .unwrap();
    assert_eq!(failed, Err(StorageError::RejectedOperation));
    assert!(authority.is_available());
    assert_eq!(
        authority.authenticate(&token).await.unwrap().character,
        original
    );
    let revision = authority
        .try_checkpoint(sample)
        .unwrap()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(Some(revision), original.revision.checked_next());
    let ordered = authority
        .try_reconcile_location(original.world, original.character)
        .unwrap()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ordered.revision, revision);
    assert_eq!(ordered.position, Position::new(300, 0));
}

async fn await_idle_migration_lock(sql: &Client) {
    timeout(DEADLINE, async {
        let id = 0x5442_474F_5253_4348_i64;
        loop {
            let captured = sql
                .query_one("SELECT pg_try_advisory_lock($1)", &[&id])
                .await
                .unwrap()
                .get::<_, bool>(0);
            if captured {
                sql.query_one("SELECT pg_advisory_unlock($1)", &[&id])
                    .await
                    .unwrap();
                return;
            }
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("fixture workers release migration lock");
}

async fn stored_catalog(sql: &Client) -> [u8; 32] {
    let row = sql
        .query_one(
            "SELECT catalog_digest FROM tbg_origins.worlds WHERE world_id = 1",
            &[],
        )
        .await
        .unwrap();
    row.get::<_, &[u8]>(0).try_into().unwrap()
}

async fn location(sql: &Client, character: i64) -> (i64, i32, i32, i64) {
    let row = sql
        .query_one(
            "SELECT region_id, x_cm, z_cm, character_revision FROM tbg_origins.character_locations
         WHERE world_id = 1 AND character_id = $1",
            &[&character],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2), row.get(3))
}
