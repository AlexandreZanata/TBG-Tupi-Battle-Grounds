//! Real PostgreSQL Expand-and-Contract migrator (`0004-0005`) and fenced `region_ownership` SQL adapter (`BE022`).

use tokio_postgres::Client;

use crate::error::{BackendError, BackendResult};
use crate::ids::{OwnerGeneration, WorldId, sha256_bytes};

/// Embedded additive Expand-and-Contract backend migrations preserving `0001-0003`.
pub const MIGRATION_0004_SQL: &str =
    include_str!("../../../migrations/backend/0004-be-accounts-economy.sql");
pub const MIGRATION_0005_SQL: &str =
    include_str!("../../../migrations/backend/0005-be-commerce-social-ops.sql");

/// Static metadata for each Expand-and-Contract backend migration.
#[derive(Debug, Clone, Copy)]
pub struct BackendMigration {
    pub version: i32,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const BACKEND_MIGRATIONS: &[BackendMigration] = &[
    BackendMigration {
        version: 4,
        name: "0004-be-accounts-economy.sql",
        sql: MIGRATION_0004_SQL,
    },
    BackendMigration {
        version: 5,
        name: "0005-be-commerce-social-ops.sql",
        sql: MIGRATION_0005_SQL,
    },
];

/// Computes deterministic SHA-256 checksum for a backend SQL migration.
pub fn migration_checksum(migration: &BackendMigration) -> [u8; 32] {
    sha256_bytes(migration.sql.as_bytes())
}

/// Applies `0004-0005` idempotently under bounded `lock_timeout` and `statement_timeout`
/// and verifies checksums against `tbg_origins.backend_schema_migrations`.
pub async fn apply_backend_migrations(client: &mut Client) -> BackendResult<Vec<i32>> {
    let mut applied = Vec::new();
    for mig in BACKEND_MIGRATIONS {
        let checksum = migration_checksum(mig);
        let tx = client
            .transaction()
            .await
            .map_err(|e| BackendError::DatabaseUnavailable(format!("begin tx: {e}")))?;
        tx.batch_execute("SET LOCAL lock_timeout = '3s'; SET LOCAL statement_timeout = '30s';")
            .await
            .map_err(|e| BackendError::DatabaseUnavailable(format!("set timeouts: {e}")))?;

        // Check if table exists and whether this version was already applied.
        let exists: bool = tx
            .query_one(
                "SELECT EXISTS (
                    SELECT 1 FROM information_schema.tables
                    WHERE table_schema = 'tbg_origins'
                      AND table_name = 'backend_schema_migrations'
                )",
                &[],
            )
            .await
            .map_err(|e| BackendError::DatabaseUnavailable(format!("check migrations table: {e}")))?
            .get(0);

        if exists {
            if let Some(row) = tx
                .query_opt(
                    "SELECT checksum FROM tbg_origins.backend_schema_migrations WHERE version = $1",
                    &[&mig.version],
                )
                .await
                .map_err(|e| BackendError::DatabaseUnavailable(format!("query checksum: {e}")))?
            {
                let stored: Vec<u8> = row.get(0);
                if stored.as_slice() != checksum.as_slice() {
                    return Err(BackendError::ContentValidation(format!(
                        "migration {} checksum drift detected",
                        mig.name
                    )));
                }
                tx.commit()
                    .await
                    .map_err(|e| BackendError::DatabaseUnavailable(format!("commit noop: {e}")))?;
                continue;
            }
        }

        tx.batch_execute(mig.sql).await.map_err(|e| {
            BackendError::DatabaseUnavailable(format!("execute migration {}: {e}", mig.name))
        })?;
        tx.execute(
            "INSERT INTO tbg_origins.backend_schema_migrations (version, checksum)
             VALUES ($1, $2) ON CONFLICT (version) DO NOTHING",
            &[&mig.version, &checksum.as_slice()],
        )
        .await
        .map_err(|e| BackendError::DatabaseUnavailable(format!("record migration: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| BackendError::DatabaseUnavailable(format!("commit migration: {e}")))?;
        applied.push(mig.version);
    }
    Ok(applied)
}

/// Executes a fenced `owner_generation` cutover in `tbg_origins.region_ownership` (`BE023`).
/// Returns `StaleOwnerGeneration` if zero rows matched `(world_id, region_id, expected_generation)`.
pub async fn fenced_advance_region_owner(
    client: &Client,
    world_id: WorldId,
    region_id: &str,
    expected_generation: OwnerGeneration,
    new_worker_id: &str,
) -> BackendResult<OwnerGeneration> {
    let next_gen = expected_generation + 1;
    let affected = client
        .execute(
            "UPDATE tbg_origins.region_ownership
             SET owner_worker_id = $1,
                 owner_generation = $2,
                 state = 'Active',
                 updated_at = clock_timestamp()
             WHERE world_id = $3
               AND region_id = $4
               AND owner_generation = $5",
            &[
                &new_worker_id,
                &(next_gen as i64),
                &(world_id as i64),
                &region_id,
                &(expected_generation as i64),
            ],
        )
        .await
        .map_err(|e| BackendError::DatabaseUnavailable(format!("fenced region update: {e}")))?;
    if affected != 1 {
        return Err(BackendError::StaleOwnerGeneration {
            expected: next_gen,
            provided: expected_generation,
        });
    }
    Ok(next_gen)
}
