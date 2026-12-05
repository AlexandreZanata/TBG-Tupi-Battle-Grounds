//! ADR-0031 against real PostgreSQL: the migration's backfill and per-mount reads and writes.

use std::time::Duration;

use tbg_world_core::content::Catalog;

use super::{Database, DatabaseConfig, DatabasePurpose};

const MIGRATION: &str = include_str!("../../../../migrations/0008-mount-experience.sql");

fn config(var: &str, role: DatabasePurpose) -> DatabaseConfig {
    let value = std::env::var(var).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&value, role).expect("disposable test database required")
}

async fn earlier_character(admin: &tokio_postgres::Client, experience: i64) -> i64 {
    let id: i64 = admin
        .query_one(
            "INSERT INTO tbg_origins.characters(world_id,mount_content_id)
             VALUES(1,'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    admin
        .execute(
            "INSERT INTO tbg_origins.character_locations
                 (world_id,character_id,region_id,x_cm,z_cm,character_revision,experience)
             VALUES(1,$1,1,0,0,1,$2)",
            &[&id, &experience],
        )
        .await
        .unwrap();
    id
}

async fn rows(admin: &tokio_postgres::Client, character: i64) -> Vec<(String, i64)> {
    admin
        .query(
            "SELECT mount_content_id, experience FROM tbg_origins.mount_experience
             WHERE world_id = 1 AND character_id = $1 ORDER BY mount_content_id",
            &[&character],
        )
        .await
        .unwrap()
        .iter()
        .map(|row| (row.get(0), row.get(1)))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn adr0031_backfill_then_each_mount_is_stored_and_restored_on_its_own() {
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let catalog = Catalog::shipped().unwrap();
    Database::migrate(&migrator, &catalog).await.unwrap();
    let admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();

    // Re-run the migration over characters that earned experience under the shared rule.
    let veteran = earlier_character(&admin, 180).await;
    let newcomer = earlier_character(&admin, 0).await;
    admin
        .batch_execute("DROP TABLE tbg_origins.mount_experience")
        .await
        .unwrap();
    admin.batch_execute(MIGRATION).await.unwrap();
    assert_eq!(
        rows(&admin, veteran).await,
        [("starter-mount".to_owned(), 180)],
        "earlier experience belongs to the starter mount"
    );
    assert!(rows(&admin, newcomer).await.is_empty());

    let authority = Database::open_authority(&runtime, &catalog).await.unwrap();
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    let issued = authority
        .issue_credential(&token, Duration::from_secs(60))
        .await
        .unwrap();
    let fresh = authority.authenticate(&token).await.unwrap();
    assert_eq!(fresh.character.experience, 0);
    assert!(fresh.stabled.is_empty());

    // The last Carnotaurus write is stale and must not lower its stored value.
    for (mount, experience) in [
        ("starter-mount", 120),
        ("carnotaurus-forest", 45),
        ("ankylosaurus-moss", 7),
        ("carnotaurus-forest", 10),
    ] {
        authority
            .try_record_experience(
                issued.world,
                issued.character,
                tbg_world_core::MountLedger::Coat(mount.to_owned()),
                experience,
            )
            .unwrap()
            .await
            .unwrap()
            .unwrap();
    }
    let stored = authority.authenticate(&token).await.unwrap();
    assert_eq!(
        stored.character.experience, 120,
        "the login rides the starter"
    );
    assert_eq!(
        stored.stabled,
        [
            ("ankylosaurus-moss".to_owned(), 7),
            ("carnotaurus-forest".to_owned(), 45)
        ]
    );
    let reconciled = authority
        .try_reconcile_location(issued.world, issued.character)
        .unwrap()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reconciled.experience, 120);

    // Readers of the column from migration 0003 still find the starter's value only.
    let character = i64::try_from(issued.character.get()).unwrap();
    let legacy: i64 = admin
        .query_one(
            "SELECT experience FROM tbg_origins.character_locations
             WHERE world_id = 1 AND character_id = $1",
            &[&character],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(legacy, 120);
}
