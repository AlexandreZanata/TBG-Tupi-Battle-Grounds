//! Exercise civil calendar recurrence and stable occurrence identity on PostgreSQL.

use std::{env, path::Path};

use tbg_world_backend::{content::BackendCatalog, world_events::seasonal::SeasonalSchedule};

use crate::{
    load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
};

use super::schedule::materialize;

#[tokio::test]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c020_i04_i05_annual_leap_day_is_stable_and_uses_the_authored_timezone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let migration = DatabaseConfig::parse_test(
        &env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").unwrap(),
        DatabasePurpose::Migrate,
    )
    .unwrap();
    let runtime = DatabaseConfig::parse_test(
        &env::var("TBG_ORIGINS_TEST_RUNTIME_URL").unwrap(),
        DatabasePurpose::Runtime,
    )
    .unwrap();
    Database::migrate(&migration, &load_catalog(&root).unwrap())
        .await
        .unwrap();
    Database::prepare_hunting(&migration, &root).await.unwrap();
    let backend = BackendCatalog::load_from_dir(&root.join("backend")).unwrap();
    let mut event = backend
        .seasons
        .unwrap()
        .events
        .into_iter()
        .find(|event| event.id == "forest_rebirth")
        .unwrap();
    event.id = "fixture_leap_day".to_owned();
    event.schedule = SeasonalSchedule::Annual {
        timezone: "America/Cuiaba".to_owned(),
        month: 2,
        day: 29,
        duration_days: 1,
    };
    let mut conn = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let tx = conn.transaction().await.unwrap();
    for _ in 0..2 {
        materialize(&tx, &event, 4, None).await.unwrap();
    }
    let row = tx
        .query_one(
            "SELECT count(*), bool_and(
           occurrence_id=extract(epoch FROM starts_at)::bigint
           AND to_char(starts_at AT TIME ZONE 'America/Cuiaba', 'MM-DD HH24:MI')='02-29 00:00'
           AND (ends_at AT TIME ZONE 'America/Cuiaba') -
               (starts_at AT TIME ZONE 'America/Cuiaba') = interval '1 day'
         ) FROM tbg_origins.world_event_occurrences WHERE event_id=$1",
            &[&event.id],
        )
        .await
        .unwrap();
    assert!(matches!(row.get::<_, i64>(0), 1 | 2));
    assert!(row.get::<_, bool>(1));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "requires a fresh isolated Origins PostgreSQL 19 fixture"]
async fn c020_i05_publication_adopts_verified_revision_and_preserves_active_occurrence() {
    use std::sync::Arc;
    use tbg_world_backend::{content_ops::publish_content_migrator, ids::Uuid128};

    use super::{Refresh, refresh, view};
    use crate::persistence::expansion_admin;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let migrator = DatabaseConfig::parse_test(
        &env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").unwrap(),
        DatabasePurpose::Migrate,
    )
    .unwrap();
    let runtime = DatabaseConfig::parse_test(
        &env::var("TBG_ORIGINS_TEST_RUNTIME_URL").unwrap(),
        DatabasePurpose::Runtime,
    )
    .unwrap();
    Database::migrate(&migrator, &load_catalog(&root).unwrap())
        .await
        .unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();

    let old = Arc::new(BackendCatalog::load_from_dir(&root.join("backend")).unwrap());
    let next = old.revision + 1;
    let scratch = env::temp_dir().join(format!(
        "tbg-publish-{}",
        Uuid128::random_v4().unwrap().to_hyphenated()
    ));
    let target = scratch.join("backend");
    let sources = root.join("backend");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(sources.join("manifest.json")).unwrap()).unwrap();
    for file in manifest["files"].as_array().unwrap() {
        let path = file["path"].as_str().unwrap();
        let dest = target.join(path);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(sources.join(path), dest).unwrap();
    }
    manifest["revision"] = next.into();
    std::fs::write(target.join("manifest.json"), manifest.to_string()).unwrap();

    let mut authority = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let pending = Arc::new(BackendCatalog::load_from_dir(&target).unwrap());
    assert!(
        refresh(
            &mut authority,
            Refresh {
                catalog: pending.clone(),
                root: Some(scratch.clone()),
                verified: false,
            }
        )
        .await
        .is_err()
    );

    expansion_admin(
        &migrator,
        &root,
        "fixture-operator",
        "publication witness",
        &["start-event", "forest_rebirth", "30"],
    )
    .await
    .unwrap();
    let before = refresh(
        &mut authority,
        Refresh {
            catalog: old.clone(),
            root: Some(scratch.clone()),
            verified: true,
        },
    )
    .await
    .unwrap();
    let original = view(&before.occurrences, "capital").active.unwrap();
    assert_eq!(original.revision, u64::from(old.revision));

    let mut publisher = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    publish_content_migrator(
        &mut publisher,
        &target,
        &root.join("../assets/registry.json"),
        "fixture-operator",
        "publish tested revision",
        &[],
    )
    .await
    .unwrap();
    let after = refresh(
        &mut authority,
        Refresh {
            catalog: before.catalog,
            root: Some(scratch.clone()),
            verified: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(after.catalog.revision, next);
    let pinned = view(&after.occurrences, "capital").active.unwrap();
    assert_eq!(
        (pinned.occurrence, pinned.revision),
        (original.occurrence, original.revision)
    );
    std::fs::remove_dir_all(scratch).unwrap();
}
