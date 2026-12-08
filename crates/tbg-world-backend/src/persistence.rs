//! PostgreSQL migrator for backend schema `1004`-`1022` and the fenced `region_ownership` adapter (`BE022`).

use std::time::Duration;

use tokio_postgres::{Client, GenericClient, Transaction};

use crate::error::{BackendError, BackendResult};
use crate::ids::{OwnerGeneration, WorldId, sha256_bytes};

/// Embedded backend migrations; they extend the server schema `1..3` without changing it.
pub const MIGRATION_1004_SQL: &str =
    include_str!("../../../migrations/backend/1004-be-accounts-economy.sql");
pub const MIGRATION_1005_SQL: &str =
    include_str!("../../../migrations/backend/1005-be-commerce-social-ops.sql");
pub const MIGRATION_1006_SQL: &str =
    include_str!("../../../migrations/backend/1006-be-wiring-runtime.sql");
pub const MIGRATION_1007_SQL: &str =
    include_str!("../../../migrations/backend/1007-tupi-coins-authority.sql");
pub const MIGRATION_1008_SQL: &str =
    include_str!("../../../migrations/backend/1008-npc-commerce.sql");
pub const MIGRATION_1009_SQL: &str =
    include_str!("../../../migrations/backend/1009-workshop-crafting.sql");
pub const MIGRATION_1010_SQL: &str =
    include_str!("../../../migrations/backend/1010-individual-weapons.sql");
pub const MIGRATION_1011_SQL: &str =
    include_str!("../../../migrations/backend/1011-mount-equipment.sql");
pub const MIGRATION_1012_SQL: &str =
    include_str!("../../../migrations/backend/1012-life-and-justice.sql");
pub const MIGRATION_1013_SQL: &str =
    include_str!("../../../migrations/backend/1013-weapon-durability.sql");
pub const MIGRATION_1014_SQL: &str =
    include_str!("../../../migrations/backend/1014-regional-production.sql");
pub const MIGRATION_1015_SQL: &str =
    include_str!("../../../migrations/backend/1015-dinosaur-commerce.sql");
pub const MIGRATION_1016_SQL: &str =
    include_str!("../../../migrations/backend/1016-mount-customization.sql");
pub const MIGRATION_1017_SQL: &str =
    include_str!("../../../migrations/backend/1017-explorer-outfit.sql");
pub const MIGRATION_1018_SQL: &str =
    include_str!("../../../migrations/backend/1018-lawless-frontier.sql");
pub const MIGRATION_1019_SQL: &str =
    include_str!("../../../migrations/backend/1019-justice-statuses.sql");
pub const MIGRATION_1020_SQL: &str =
    include_str!("../../../migrations/backend/1020-map-discovery.sql");
pub const MIGRATION_1021_SQL: &str =
    include_str!("../../../migrations/backend/1021-chronicles.sql");
pub const MIGRATION_1022_SQL: &str =
    include_str!("../../../migrations/backend/1022-ancestral-arena.sql");

/// Static metadata for each backend migration.
#[derive(Debug, Clone, Copy)]
pub struct BackendMigration {
    pub version: i32,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Ordered backend migrations. Versions start at 1004 so they never overlap the
/// server's `tbg_origins.schema_migrations` versions.
pub const BACKEND_MIGRATIONS: &[BackendMigration] = &[
    BackendMigration {
        version: 1004,
        name: "1004-be-accounts-economy.sql",
        sql: MIGRATION_1004_SQL,
    },
    BackendMigration {
        version: 1005,
        name: "1005-be-commerce-social-ops.sql",
        sql: MIGRATION_1005_SQL,
    },
    BackendMigration {
        version: 1006,
        name: "1006-be-wiring-runtime.sql",
        sql: MIGRATION_1006_SQL,
    },
    BackendMigration {
        version: 1007,
        name: "1007-tupi-coins-authority.sql",
        sql: MIGRATION_1007_SQL,
    },
    BackendMigration {
        version: 1008,
        name: "1008-npc-commerce.sql",
        sql: MIGRATION_1008_SQL,
    },
    BackendMigration {
        version: 1009,
        name: "1009-workshop-crafting.sql",
        sql: MIGRATION_1009_SQL,
    },
    BackendMigration {
        version: 1010,
        name: "1010-individual-weapons.sql",
        sql: MIGRATION_1010_SQL,
    },
    BackendMigration {
        version: 1011,
        name: "1011-mount-equipment.sql",
        sql: MIGRATION_1011_SQL,
    },
    BackendMigration {
        version: 1012,
        name: "1012-life-and-justice.sql",
        sql: MIGRATION_1012_SQL,
    },
    BackendMigration {
        version: 1013,
        name: "1013-weapon-durability.sql",
        sql: MIGRATION_1013_SQL,
    },
    BackendMigration {
        version: 1014,
        name: "1014-regional-production.sql",
        sql: MIGRATION_1014_SQL,
    },
    BackendMigration {
        version: 1015,
        name: "1015-dinosaur-commerce.sql",
        sql: MIGRATION_1015_SQL,
    },
    BackendMigration {
        version: 1016,
        name: "1016-mount-customization.sql",
        sql: MIGRATION_1016_SQL,
    },
    BackendMigration {
        version: 1017,
        name: "1017-explorer-outfit.sql",
        sql: MIGRATION_1017_SQL,
    },
    BackendMigration {
        version: 1018,
        name: "1018-lawless-frontier.sql",
        sql: MIGRATION_1018_SQL,
    },
    BackendMigration {
        version: 1019,
        name: "1019-justice-statuses.sql",
        sql: MIGRATION_1019_SQL,
    },
    BackendMigration {
        version: 1020,
        name: "1020-map-discovery.sql",
        sql: MIGRATION_1020_SQL,
    },
    BackendMigration {
        version: 1021,
        name: "1021-chronicles.sql",
        sql: MIGRATION_1021_SQL,
    },
    BackendMigration {
        version: 1022,
        name: "1022-ancestral-arena.sql",
        sql: MIGRATION_1022_SQL,
    },
];

/// Server migrations whose objects (`worlds`, `regions`, `characters`) the
/// backend schema references; their recorded checksums must match exactly.
const SERVER_PREREQUISITES: &[(i32, &str)] = &[
    (1, include_str!("../../../migrations/0001-foundation.sql")),
    (
        2,
        include_str!("../../../migrations/0002-authoritative-writes.sql"),
    ),
    (
        3,
        include_str!("../../../migrations/0003-character-experience.sql"),
    ),
];

/// Same key as `MIGRATION_LOCK` in `tbg-world-server/src/persistence/schema.rs`.
/// Held shared: backend DDL may run beside server runtime sessions (which also
/// hold it shared) but never during a server migration (which holds it exclusive).
const SERVER_MIGRATION_LOCK: i64 = 0x5442_474F_5253_4348;
/// "TBGOBEMG": serializes backend migrators against each other.
const BACKEND_MIGRATION_LOCK: i64 = 0x5442_474F_4245_4D47;

/// Computes the SHA-256 checksum recorded for a backend migration.
pub fn migration_checksum(migration: &BackendMigration) -> [u8; 32] {
    sha256_bytes(migration.sql.as_bytes())
}

/// Applies pending backend migrations, one transaction per version, and
/// verifies the checksum of every version already recorded.
///
/// Each transaction holds the server migration lock shared and the backend
/// migration lock exclusively (otherwise `DatabaseUnavailable` "busy"), checks
/// that server versions `1..3` are installed unchanged, and rejects a history
/// that records a version this binary does not know.
pub async fn apply_backend_migrations(client: &mut Client) -> BackendResult<Vec<i32>> {
    let mut applied = Vec::new();
    for (index, migration) in BACKEND_MIGRATIONS.iter().enumerate() {
        let tx = begin_migration(client).await?;
        let recorded = recorded_backend_prefix(&tx).await?;
        if recorded > index {
            tx.commit()
                .await
                .map_err(unavailable("commit verified migration"))?;
            continue;
        }
        if recorded < index {
            return Err(incompatible(format!(
                "backend history changed while migrating {}",
                migration.name
            )));
        }
        tx.batch_execute(migration.sql).await.map_err(|e| {
            BackendError::DatabaseUnavailable(format!("execute migration {}: {e}", migration.name))
        })?;
        let checksum = migration_checksum(migration);
        tx.execute(
            "INSERT INTO tbg_origins.backend_schema_migrations (version, checksum)
             VALUES ($1, $2)",
            &[&migration.version, &checksum.as_slice()],
        )
        .await
        .map_err(unavailable("record migration"))?;
        tx.commit().await.map_err(unavailable("commit migration"))?;
        applied.push(migration.version);
    }
    Ok(applied)
}

async fn begin_migration(client: &mut Client) -> BackendResult<Transaction<'_>> {
    let tx = client
        .transaction()
        .await
        .map_err(unavailable("begin migration"))?;
    tx.batch_execute(
        "SET LOCAL lock_timeout = '3s';
         SET LOCAL statement_timeout = '30s';
         SET LOCAL search_path = pg_catalog;",
    )
    .await
    .map_err(unavailable("set migration limits"))?;
    try_lock(
        &tx,
        "SELECT pg_try_advisory_xact_lock_shared($1)",
        SERVER_MIGRATION_LOCK,
    )
    .await?;
    try_lock(
        &tx,
        "SELECT pg_try_advisory_xact_lock($1)",
        BACKEND_MIGRATION_LOCK,
    )
    .await?;
    verify_server_prerequisites(&tx).await?;
    Ok(tx)
}

async fn try_lock(tx: &Transaction<'_>, sql: &str, key: i64) -> BackendResult<()> {
    let locked: bool = tx
        .query_one(sql, &[&key])
        .await
        .map_err(unavailable("advisory lock"))?
        .try_get(0)
        .map_err(unavailable("advisory lock result"))?;
    if !locked {
        return Err(BackendError::DatabaseUnavailable(
            "busy: a server or backend migration holds the schema lock".into(),
        ));
    }
    Ok(())
}

async fn verify_server_prerequisites(tx: &Transaction<'_>) -> BackendResult<()> {
    if !relation_exists(tx, "tbg_origins.schema_migrations").await? {
        return Err(incompatible(
            "server schema versions 1..3 are not installed",
        ));
    }
    let rows = tx
        .query(
            "SELECT version, checksum FROM tbg_origins.schema_migrations
             WHERE version BETWEEN 1 AND 3 ORDER BY version",
            &[],
        )
        .await
        .map_err(unavailable("read server migrations"))?;
    if rows.len() != SERVER_PREREQUISITES.len() {
        return Err(incompatible(
            "server schema versions 1..3 are not all installed",
        ));
    }
    for (row, (version, sql)) in rows.iter().zip(SERVER_PREREQUISITES) {
        let stored_version: i32 = row.try_get(0).map_err(unavailable("server version"))?;
        let stored_checksum: &[u8] = row.try_get(1).map_err(unavailable("server checksum"))?;
        if stored_version != *version || stored_checksum != sha256_bytes(sql.as_bytes()) {
            return Err(incompatible(format!(
                "server migration {version} differs from the one this binary requires"
            )));
        }
    }
    Ok(())
}

/// Returns how many leading `BACKEND_MIGRATIONS` the database records, after
/// checking each recorded checksum and rejecting unknown or newer versions.
async fn recorded_backend_prefix(tx: &Transaction<'_>) -> BackendResult<usize> {
    if !relation_exists(tx, "tbg_origins.backend_schema_migrations").await? {
        return Ok(0);
    }
    // One extra row detects an unknown trailing version without reading an
    // unbounded history.
    let limit = i64::try_from(BACKEND_MIGRATIONS.len() + 1)
        .map_err(|_| BackendError::InvalidState("migration count exceeds bigint".into()))?;
    let rows = tx
        .query(
            "SELECT version, checksum FROM tbg_origins.backend_schema_migrations
             ORDER BY version LIMIT $1",
            &[&limit],
        )
        .await
        .map_err(unavailable("read backend migrations"))?;
    let latest = BACKEND_MIGRATIONS.last().map_or(0, |m| m.version);
    if rows.len() > BACKEND_MIGRATIONS.len() {
        return Err(newer_than_binary(latest));
    }
    for (row, known) in rows.iter().zip(BACKEND_MIGRATIONS) {
        let version: i32 = row.try_get(0).map_err(unavailable("backend version"))?;
        let checksum: &[u8] = row.try_get(1).map_err(unavailable("backend checksum"))?;
        if version > latest {
            return Err(newer_than_binary(latest));
        }
        if version != known.version {
            return Err(incompatible(format!(
                "backend history records version {version} where {} was expected",
                known.version
            )));
        }
        if checksum != migration_checksum(known).as_slice() {
            return Err(incompatible(format!(
                "migration {} checksum drift detected",
                known.name
            )));
        }
    }
    Ok(rows.len())
}

async fn relation_exists(tx: &Transaction<'_>, name: &str) -> BackendResult<bool> {
    tx.query_one("SELECT to_regclass($1) IS NOT NULL", &[&name])
        .await
        .map_err(unavailable("check relation"))?
        .try_get(0)
        .map_err(unavailable("check relation result"))
}

fn newer_than_binary(latest: i32) -> BackendError {
    incompatible(format!(
        "database records a backend migration newer than {latest}; deploy a newer binary"
    ))
}

fn incompatible(message: impl Into<String>) -> BackendError {
    BackendError::DeploymentRejected(format!("backend schema incompatible: {}", message.into()))
}

fn unavailable(context: &'static str) -> impl FnOnce(tokio_postgres::Error) -> BackendError {
    move |e| BackendError::DatabaseUnavailable(format!("{context}: {e}"))
}

/// Advances `owner_generation` by exactly one for `(world_id, region_content_id)`
/// when the caller still holds `expected_generation`, marks the row `Active`,
/// and renews its lease to `now + lease` (`BE023`).
///
/// Pass a `Transaction` so the cutover commits with the caller's other writes
/// and `SET LOCAL lock_timeout` bounds the row lock; on an autocommit `Client`
/// the `SET LOCAL` has no effect and the session `lock_timeout` applies.
/// Returns `NotFound` for a missing ownership row and `StaleOwnerGeneration`
/// (with the stored generation as `expected`) when the fence does not match.
pub async fn fenced_advance_region_owner(
    client: &(impl GenericClient + Sync),
    world_id: WorldId,
    region_content_id: &str,
    expected_generation: OwnerGeneration,
    new_worker_id: &str,
    lease: Duration,
) -> BackendResult<OwnerGeneration> {
    let world = i64::try_from(world_id)
        .map_err(|_| BackendError::InvalidInput("world_id exceeds bigint".into()))?;
    let expected = i64::try_from(expected_generation)
        .map_err(|_| BackendError::InvalidInput("owner_generation exceeds bigint".into()))?;
    let next = expected
        .checked_add(1)
        .ok_or_else(|| BackendError::InvalidState("owner_generation overflow".into()))?;
    let lease_ms = i64::try_from(lease.as_millis())
        .ok()
        .filter(|ms| *ms > 0)
        .ok_or_else(|| BackendError::InvalidInput("lease must be 1 ms..=i64::MAX ms".into()))?;

    client
        .batch_execute("SET LOCAL lock_timeout = '1s'")
        .await
        .map_err(unavailable("set fenced lock timeout"))?;
    let advanced = client
        .query_opt(
            "UPDATE tbg_origins.region_ownership
             SET owner_worker_id = $1,
                 owner_generation = $2,
                 state = 'Active',
                 lease_expires_at = clock_timestamp() + $3::bigint * interval '1 millisecond',
                 updated_at = clock_timestamp()
             WHERE world_id = $4
               AND region_content_id = $5
               AND owner_generation = $6
             RETURNING owner_generation",
            &[
                &new_worker_id,
                &next,
                &lease_ms,
                &world,
                &region_content_id,
                &expected,
            ],
        )
        .await
        .map_err(unavailable("fenced region update"))?;
    if advanced.is_some() {
        return OwnerGeneration::try_from(next)
            .map_err(|_| BackendError::InvalidState("owner_generation out of range".into()));
    }
    stale_or_missing(client, world, region_content_id, expected_generation).await
}

/// Explains a fenced update that matched no row: missing region or stale generation.
async fn stale_or_missing(
    client: &(impl GenericClient + Sync),
    world: i64,
    region_content_id: &str,
    provided: OwnerGeneration,
) -> BackendResult<OwnerGeneration> {
    let current = client
        .query_opt(
            "SELECT owner_generation FROM tbg_origins.region_ownership
             WHERE world_id = $1 AND region_content_id = $2",
            &[&world, &region_content_id],
        )
        .await
        .map_err(unavailable("read region owner"))?;
    let Some(row) = current else {
        return Err(BackendError::NotFound(format!(
            "region_ownership {world}/{region_content_id}"
        )));
    };
    let stored: i64 = row
        .try_get(0)
        .map_err(unavailable("region owner generation"))?;
    let expected = OwnerGeneration::try_from(stored)
        .map_err(|_| BackendError::InvalidState("stored owner_generation is negative".into()))?;
    Err(BackendError::StaleOwnerGeneration { expected, provided })
}
