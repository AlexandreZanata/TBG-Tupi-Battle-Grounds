//! Migration checksum, application marker, and durable catalog admission.

use std::time::Duration;

use sha2::{Digest, Sha256};
use tbg_world_core::content::{Catalog, CatalogDigest, RegionDefinition};
use tbg_world_core::{Position, RegionId, WorldId};
use tokio::time::timeout;
use tokio_postgres::{Client, GenericClient, Transaction};

use super::{DatabaseConfig, DatabasePurpose, StorageError};

const MIGRATION: &str = include_str!("../../../../migrations/0001-foundation.sql");
const MIGRATION_VERSION: i32 = 1;
const MIGRATION_LOCK: i64 = 0x5442_474F_5253_4348;
const AUTHORITY_LOCK: i64 = 0x5442_474F_5241_5554;
const MIGRATION_DEADLINE: Duration = Duration::from_secs(8);

pub(super) struct CatalogBinding {
    digest: CatalogDigest,
    regions: [RegionDefinition; 2],
    pub(super) mount_key: String,
    footprint: i32,
}

impl CatalogBinding {
    pub(super) fn new(catalog: &Catalog) -> Result<Self, StorageError> {
        let capital = catalog
            .region("capital")
            .ok_or(StorageError::Incompatible)?;
        let forest = catalog
            .region("outer-forest")
            .ok_or(StorageError::Incompatible)?;
        Ok(Self {
            digest: catalog.digest(),
            regions: [capital.clone(), forest.clone()],
            mount_key: catalog.mount().key().to_owned(),
            footprint: catalog.mount().footprint_half_extent_cm(),
        })
    }

    pub(super) fn capital_spawn(&self) -> Position {
        self.regions[0].default_spawn_position()
    }

    pub(super) fn validate_placement(
        &self,
        world: WorldId,
        region: RegionId,
        position: Position,
    ) -> Result<(), StorageError> {
        let index = usize::try_from(region.get() - 1).ok();
        if world != WorldId::FIRST
            || !index
                .and_then(|index| self.regions.get(index))
                .is_some_and(|region| region.is_walkable(position, self.footprint))
        {
            return Err(StorageError::InvalidPlacement);
        }
        Ok(())
    }
}

pub(super) async fn migrate(
    config: &DatabaseConfig,
    catalog: &Catalog,
) -> Result<(), StorageError> {
    let binding = CatalogBinding::new(catalog)?;
    let mut client = config.connect(DatabasePurpose::Migrate, None, None).await?;
    timeout(
        MIGRATION_DEADLINE,
        migrate_transaction(&mut client, &binding),
    )
    .await
    .map_err(|_| StorageError::UnknownOutcome)?
}

async fn migrate_transaction(
    client: &mut Client,
    binding: &CatalogBinding,
) -> Result<(), StorageError> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let locked: bool = tx
        .query_one("SELECT pg_try_advisory_xact_lock($1)", &[&MIGRATION_LOCK])
        .await
        .map_err(|_| StorageError::Unavailable)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if !locked {
        return Err(StorageError::Busy);
    }

    if !has_schema(&tx).await? {
        check_empty_database(&tx).await?;
        initialize(&tx, binding).await?;
    }
    verify(&tx, binding).await?;
    tx.commit().await.map_err(super::commit_failure)
}

async fn has_schema(tx: &Transaction<'_>) -> Result<bool, StorageError> {
    tx.query_one(
        "SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = 'tbg_origins')",
        &[],
    )
    .await
    .map_err(|_| StorageError::Unavailable)?
    .try_get(0)
    .map_err(|_| StorageError::Incompatible)
}

async fn check_empty_database(tx: &Transaction<'_>) -> Result<(), StorageError> {
    let empty: bool = tx
        .query_one(
            "SELECT NOT EXISTS (
                 SELECT 1 FROM pg_namespace
                 WHERE nspname NOT IN ('pg_catalog', 'information_schema', 'public', 'pg_toast')
             ) AND NOT EXISTS (
                 SELECT 1 FROM pg_class WHERE relnamespace = 'public'::regnamespace
             ) AND NOT EXISTS (
                 SELECT 1 FROM pg_proc WHERE pronamespace = 'public'::regnamespace
             ) AND NOT EXISTS (
                 SELECT 1 FROM pg_type WHERE typnamespace = 'public'::regnamespace
             ) AND NOT EXISTS (
                 SELECT 1 FROM pg_extension WHERE extname <> 'plpgsql'
             )",
            &[],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if !empty {
        return Err(StorageError::Incompatible);
    }
    Ok(())
}

async fn initialize(tx: &Transaction<'_>, binding: &CatalogBinding) -> Result<(), StorageError> {
    tx.batch_execute(MIGRATION)
        .await
        .map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.application VALUES (true, 'TBG-ORIGINS')",
        &[],
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    let checksum = Sha256::digest(MIGRATION.as_bytes());
    tx.execute(
        "INSERT INTO tbg_origins.schema_migrations VALUES ($1, $2)",
        &[&MIGRATION_VERSION, &&checksum[..]],
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.worlds VALUES (1, $1)",
        &[&&binding.digest[..]],
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.regions VALUES (1, 1, $1), (1, 2, $2)",
        &[&binding.regions[0].key(), &binding.regions[1].key()],
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    Ok(())
}

/// The session holds a shared migration lock until its writer connection closes.
pub(super) async fn admit_runtime(
    client: &Client,
    binding: &CatalogBinding,
) -> Result<(), StorageError> {
    timeout(MIGRATION_DEADLINE, async {
        let locked: bool = client
            .query_one("SELECT pg_try_advisory_lock_shared($1)", &[&MIGRATION_LOCK])
            .await
            .map_err(|_| StorageError::Unavailable)?
            .try_get(0)
            .map_err(|_| StorageError::Incompatible)?;
        if !locked {
            return Err(StorageError::Busy);
        }
        verify(client, binding).await?;
        Ok(())
    })
    .await
    .map_err(|_| StorageError::Unavailable)?
}

/// The connection holding this lock is the only checkpoint writer.
pub(super) async fn admit_authority(client: &Client) -> Result<(), StorageError> {
    let row = timeout(
        MIGRATION_DEADLINE,
        client.query_one("SELECT pg_try_advisory_lock($1)", &[&AUTHORITY_LOCK]),
    )
    .await
    .map_err(|_| StorageError::Unavailable)?
    .map_err(|_| StorageError::Unavailable)?;
    match row.try_get(0) {
        Ok(true) => Ok(()),
        Ok(false) => Err(StorageError::Busy),
        Err(_) => Err(StorageError::Incompatible),
    }
}

pub(super) async fn release_authority(client: &Client) -> bool {
    client
        .query_one("SELECT pg_advisory_unlock($1)", &[&AUTHORITY_LOCK])
        .await
        .ok()
        .and_then(|row| row.try_get(0).ok())
        == Some(true)
}

async fn verify(
    client: &(impl GenericClient + Sync),
    binding: &CatalogBinding,
) -> Result<(), StorageError> {
    let marker: bool = client
        .query_one(
            "SELECT count(*) = 1 AND bool_and(application_id = 'TBG-ORIGINS')
                 FROM tbg_origins.application",
            &[],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if !marker {
        return Err(StorageError::Incompatible);
    }
    let checksum = Sha256::digest(MIGRATION.as_bytes());
    let migrations = client
        .query(
            "SELECT version, checksum FROM tbg_origins.schema_migrations LIMIT 2",
            &[],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    let [migration] = migrations.as_slice() else {
        return Err(StorageError::Incompatible);
    };
    if migration.try_get::<_, i32>(0).ok() != Some(MIGRATION_VERSION)
        || migration.try_get::<_, &[u8]>(1).ok() != Some(&checksum[..])
    {
        return Err(StorageError::Incompatible);
    }
    verify_relations(client).await?;
    verify_catalog(client, binding).await
}

async fn verify_relations(client: &(impl GenericClient + Sync)) -> Result<(), StorageError> {
    let complete: bool = client
        .query_one(
            "SELECT NOT EXISTS (
                 SELECT 1 FROM unnest(ARRAY[
                    'tbg_origins.worlds', 'tbg_origins.regions', 'tbg_origins.characters',
                    'tbg_origins.character_locations', 'tbg_origins.dev_credentials',
                    'tbg_origins.character_balances', 'tbg_origins.transfer_receipts',
                    'tbg_origins.reward_receipts'
                 ]) AS expected(name)
                 LEFT JOIN pg_class relation ON relation.oid = to_regclass(expected.name)
                 WHERE relation.relkind IS DISTINCT FROM 'r'
             )",
            &[],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if !complete {
        return Err(StorageError::Incompatible);
    }
    Ok(())
}

async fn verify_catalog(
    client: &(impl GenericClient + Sync),
    binding: &CatalogBinding,
) -> Result<(), StorageError> {
    let worlds = client
        .query(
            "SELECT world_id, catalog_digest FROM tbg_origins.worlds LIMIT 2",
            &[],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    let [world] = worlds.as_slice() else {
        return Err(StorageError::Incompatible);
    };
    if world.try_get::<_, i64>(0).ok() != Some(1)
        || world.try_get::<_, &[u8]>(1).ok() != Some(&binding.digest[..])
    {
        return Err(StorageError::Incompatible);
    }

    let regions = client
        .query(
            "SELECT world_id, region_id, region_content_id FROM tbg_origins.regions
             ORDER BY world_id, region_id LIMIT 3",
            &[],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    if regions.len() != binding.regions.len() {
        return Err(StorageError::Incompatible);
    }
    for ((row, definition), region_id) in regions.iter().zip(&binding.regions).zip(1_i64..) {
        if row.try_get::<_, i64>(0).ok() != Some(1)
            || row.try_get::<_, i64>(1).ok() != Some(region_id)
            || row.try_get::<_, &str>(2).ok() != Some(definition.key())
        {
            return Err(StorageError::Incompatible);
        }
    }
    Ok(())
}
