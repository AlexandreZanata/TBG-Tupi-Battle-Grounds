//! PostgreSQL migration checksums, initial schema verification, and catalog rebinding.

use sha2::{Digest, Sha256};
use tbg_world_core::climate::ClimateConfig;
use tbg_world_core::content::{Catalog, CatalogDigest, RewardDefinition};
use tbg_world_core::{Position, RegionId, WorldId};
use tokio::time::timeout;
use tokio_postgres::{Client, GenericClient, Transaction};

use super::super::{DatabaseConfig, DatabasePurpose, StorageError, climate, commit_failure};
use super::{AUTHORITY_LOCK, CatalogBinding, MIGRATION_DEADLINE, MIGRATION_LOCK, durable_positive};

struct Migration {
    version: i32,
    sql: &'static str,
}

const FOUNDATION: Migration = Migration {
    version: 1,
    sql: include_str!("../../../../../migrations/0001-foundation.sql"),
};
const MIGRATIONS: &[Migration] = &[
    FOUNDATION,
    Migration {
        version: 2,
        sql: include_str!("../../../../../migrations/0002-authoritative-writes.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("../../../../../migrations/0003-character-experience.sql"),
    },
    Migration {
        version: 4,
        sql: include_str!("../../../../../migrations/0004-preview-accounts.sql"),
    },
    Migration {
        version: 5,
        sql: include_str!("../../../../../migrations/0005-signup-appearance.sql"),
    },
    Migration {
        version: 6,
        sql: include_str!("../../../../../migrations/0006-farmer-barter.sql"),
    },
    Migration {
        version: 7,
        sql: include_str!("../../../../../migrations/0007-ground-loot.sql"),
    },
    Migration {
        version: 8,
        sql: include_str!("../../../../../migrations/0008-mount-experience.sql"),
    },
    Migration {
        version: 9,
        sql: include_str!("../../../../../migrations/0009-outpost-vault.sql"),
    },
    Migration {
        version: 10,
        sql: include_str!("../../../../../migrations/0010-genetic-core.sql"),
    },
    Migration {
        version: 11,
        sql: include_str!("../../../../../migrations/0011-character-appearance.sql"),
    },
    Migration {
        version: 12,
        sql: include_str!("../../../../../migrations/0012-player-identities.sql"),
    },
    Migration {
        version: 13,
        sql: include_str!("../../../../../migrations/0013-living-skies.sql"),
    },
];

pub(in crate::persistence) async fn migrate(
    config: &DatabaseConfig,
    catalog: &Catalog,
) -> Result<(), StorageError> {
    let binding = CatalogBinding::new(catalog)?;
    let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
    timeout(
        MIGRATION_DEADLINE,
        migrate_transaction(&mut client, &binding, catalog.climate()),
    )
    .await
    .map_err(|_| StorageError::UnknownOutcome)?
}

async fn migrate_transaction(
    client: &mut Client,
    binding: &CatalogBinding,
    profile: Option<&ClimateConfig>,
) -> Result<(), StorageError> {
    let tx = offline_transaction(client).await?;
    let applied = if has_schema(&tx).await? {
        let prefix = verify_schema(&tx).await?;
        verify_catalog_mapping(&tx, binding, binding.digest).await?;
        prefix
    } else {
        check_empty_database(&tx).await?;
        initialize(&tx, binding).await?;
        1
    };
    apply_pending(&tx, applied).await?;
    climate::configure(&tx, WorldId::FIRST, profile).await?;
    verify(&tx, binding).await?;
    tx.commit().await.map_err(commit_failure)
}

pub(in crate::persistence) async fn rebind_catalog(
    config: &DatabaseConfig,
    expected: CatalogDigest,
    replacement: &Catalog,
) -> Result<(), StorageError> {
    let binding = CatalogBinding::new(replacement)?;
    let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
    timeout(
        MIGRATION_DEADLINE,
        rebind_transaction(&mut client, expected, &binding, replacement),
    )
    .await
    .map_err(|_| StorageError::UnknownOutcome)?
}

async fn rebind_transaction(
    client: &mut Client,
    expected: CatalogDigest,
    binding: &CatalogBinding,
    replacement: &Catalog,
) -> Result<(), StorageError> {
    let tx = offline_transaction(client).await?;
    let applied = verify_schema(&tx).await?;
    sync_catalog_regions_for_rebind(&tx, binding, expected).await?;
    apply_pending(&tx, applied).await?;
    verify_stored_references(&tx, binding, replacement.reward()).await?;
    verify_stored_placements(&tx, binding).await?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.worlds SET catalog_digest = $1
             WHERE world_id = 1 AND catalog_digest = $2",
            &[&&binding.digest[..], &&expected[..]],
        )
        .await
        .map_err(|_| StorageError::Unavailable)?;
    if updated != 1 {
        return Err(StorageError::Conflict);
    }
    climate::configure(&tx, WorldId::FIRST, replacement.climate()).await?;
    verify(&tx, binding).await?;
    tx.commit().await.map_err(commit_failure)
}

async fn offline_transaction(client: &mut Client) -> Result<Transaction<'_>, StorageError> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    take_exclusive(&tx, MIGRATION_LOCK).await?;
    take_exclusive(&tx, AUTHORITY_LOCK).await?;
    Ok(tx)
}

async fn take_exclusive(tx: &Transaction<'_>, lock: i64) -> Result<(), StorageError> {
    let locked: bool = tx
        .query_one("SELECT pg_try_advisory_xact_lock($1)", &[&lock])
        .await
        .map_err(|_| StorageError::Unavailable)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if !locked {
        return Err(StorageError::Busy);
    }
    Ok(())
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
    apply_migration(tx, &FOUNDATION).await?;
    tx.execute(
        "INSERT INTO tbg_origins.application VALUES (true, 'TBG-ORIGINS')",
        &[],
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.worlds VALUES (1, $1)",
        &[&&binding.digest[..]],
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    for (index, region) in binding.regions.iter().enumerate() {
        let region_id = i64::try_from(index + 1).map_err(|_| StorageError::Incompatible)?;
        tx.execute(
            "INSERT INTO tbg_origins.regions (world_id, region_id, region_content_id)
             VALUES (1, $1, $2)",
            &[&region_id, &region.key()],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    }
    Ok(())
}

async fn apply_pending(tx: &Transaction<'_>, applied: usize) -> Result<(), StorageError> {
    for migration in &MIGRATIONS[applied..] {
        apply_migration(tx, migration).await?;
    }
    Ok(())
}

async fn apply_migration(tx: &Transaction<'_>, item: &Migration) -> Result<(), StorageError> {
    tx.batch_execute(item.sql)
        .await
        .map_err(|_| StorageError::Incompatible)?;
    let checksum = Sha256::digest(item.sql.as_bytes());
    tx.execute(
        "INSERT INTO tbg_origins.schema_migrations (version, checksum) VALUES ($1, $2)",
        &[&item.version, &&checksum[..]],
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    Ok(())
}

pub(super) async fn verify(
    client: &(impl GenericClient + Sync),
    binding: &CatalogBinding,
) -> Result<(), StorageError> {
    require_current_schema(client).await?;
    verify_catalog_mapping(client, binding, binding.digest).await
}

async fn require_current_schema(client: &(impl GenericClient + Sync)) -> Result<(), StorageError> {
    if verify_schema(client).await? != MIGRATIONS.len() {
        return Err(StorageError::Incompatible);
    }
    Ok(())
}

async fn verify_schema(client: &(impl GenericClient + Sync)) -> Result<usize, StorageError> {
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
    let limit = MIGRATIONS.len() as i64 + 1;
    let history = client
        .query(
            "SELECT version, checksum FROM tbg_origins.schema_migrations
             ORDER BY version LIMIT $1",
            &[&limit],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    if history.is_empty() || history.len() > MIGRATIONS.len() {
        return Err(StorageError::Incompatible);
    }
    for (row, item) in history.iter().zip(MIGRATIONS) {
        let checksum = Sha256::digest(item.sql.as_bytes());
        if row.try_get::<_, i32>(0).ok() != Some(item.version)
            || row.try_get::<_, &[u8]>(1).ok() != Some(&checksum[..])
        {
            return Err(StorageError::Incompatible);
        }
    }
    verify_relations(client).await?;
    Ok(history.len())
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

async fn verify_catalog_mapping(
    client: &(impl GenericClient + Sync),
    binding: &CatalogBinding,
    expected: CatalogDigest,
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
        || world.try_get::<_, &[u8]>(1).ok() != Some(&expected[..])
    {
        return Err(StorageError::Incompatible);
    }

    let limit = i64::try_from(binding.regions.len() + 1).map_err(|_| StorageError::Incompatible)?;
    let regions = client
        .query(
            "SELECT world_id, region_id, region_content_id FROM tbg_origins.regions
             ORDER BY world_id, region_id LIMIT $1",
            &[&limit],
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

/// Validates existing world/region rows and appends newly authored catalog regions
/// without renumbering existing durable `region_id`s.
async fn sync_catalog_regions_for_rebind(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    expected: CatalogDigest,
) -> Result<(), StorageError> {
    let worlds = tx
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
        || world.try_get::<_, &[u8]>(1).ok() != Some(&expected[..])
    {
        return Err(StorageError::Incompatible);
    }

    let limit = i64::try_from(binding.regions.len() + 1).map_err(|_| StorageError::Incompatible)?;
    let existing = tx
        .query(
            "SELECT world_id, region_id, region_content_id FROM tbg_origins.regions
             ORDER BY world_id, region_id LIMIT $1",
            &[&limit],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    if existing.len() > binding.regions.len() {
        return Err(StorageError::Incompatible);
    }
    for ((row, definition), region_id) in existing.iter().zip(&binding.regions).zip(1_i64..) {
        if row.try_get::<_, i64>(0).ok() != Some(1)
            || row.try_get::<_, i64>(1).ok() != Some(region_id)
            || row.try_get::<_, &str>(2).ok() != Some(definition.key())
        {
            return Err(StorageError::Incompatible);
        }
    }
    for (offset, definition) in binding.regions[existing.len()..].iter().enumerate() {
        let region_id =
            i64::try_from(existing.len() + offset + 1).map_err(|_| StorageError::Incompatible)?;
        tx.execute(
            "INSERT INTO tbg_origins.regions (world_id, region_id, region_content_id)
             VALUES (1, $1, $2)",
            &[&region_id, &definition.key()],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    }
    Ok(())
}

async fn verify_stored_references(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    reward: &RewardDefinition,
) -> Result<(), StorageError> {
    let valid: bool = tx
        .query_one(
            "SELECT NOT EXISTS (
                 SELECT 1 FROM tbg_origins.characters AS c
                 LEFT JOIN tbg_origins.character_locations AS l USING (world_id, character_id)
                 WHERE c.mount_content_id <> $1 OR l.character_id IS NULL
             ) AND NOT EXISTS (
                 SELECT 1 FROM tbg_origins.character_balances WHERE currency_key <> $2
             ) AND NOT EXISTS (
                 SELECT 1 FROM tbg_origins.reward_receipts
                 WHERE currency_key <> $2 OR reward_content_id <> $3
             )",
            &[&binding.mount_key, &reward.currency_key(), &reward.key()],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if !valid {
        return Err(StorageError::Incompatible);
    }
    Ok(())
}

async fn verify_stored_placements(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
) -> Result<(), StorageError> {
    tx.batch_execute(
        "DECLARE origins_catalog_placements NO SCROLL CURSOR FOR
         SELECT world_id, region_id, x_cm, z_cm
         FROM tbg_origins.character_locations ORDER BY world_id, character_id",
    )
    .await
    .map_err(|_| StorageError::Incompatible)?;
    loop {
        let rows = tx
            .query("FETCH FORWARD 128 FROM origins_catalog_placements", &[])
            .await
            .map_err(|_| StorageError::Incompatible)?;
        if rows.is_empty() {
            return Ok(());
        }
        for row in rows {
            let world =
                WorldId::new(durable_positive(&row, 0)?).ok_or(StorageError::Incompatible)?;
            let region =
                RegionId::new(durable_positive(&row, 1)?).ok_or(StorageError::Incompatible)?;
            let x = row.try_get(2).map_err(|_| StorageError::Incompatible)?;
            let z = row.try_get(3).map_err(|_| StorageError::Incompatible)?;
            binding.validate_placement(world, region, Position::new(x, z))?;
        }
    }
}
