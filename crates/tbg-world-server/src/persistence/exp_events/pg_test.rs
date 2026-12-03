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
