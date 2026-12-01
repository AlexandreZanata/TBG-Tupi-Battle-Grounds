//! Migration checksum, application marker, and durable catalog admission.

use std::time::Duration;

use sha2::{Digest, Sha256};
use tbg_world_core::content::{Catalog, CatalogDigest, RegionDefinition, RewardDefinition};
use tbg_world_core::{Position, RegionId, WorldId};
use tokio::time::timeout;
use tokio_postgres::{Client, GenericClient, Transaction};

use super::{DatabaseConfig, DatabasePurpose, StorageError};
use crate::catalog::ordered_regions;

struct Migration {
    version: i32,
    sql: &'static str,
}

const FOUNDATION: Migration = Migration {
    version: 1,
    sql: include_str!("../../../../migrations/0001-foundation.sql"),
};
const MIGRATIONS: &[Migration] = &[
    FOUNDATION,
    Migration {
        version: 2,
        sql: include_str!("../../../../migrations/0002-authoritative-writes.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("../../../../migrations/0003-character-experience.sql"),
    },
];
const MIGRATION_LOCK: i64 = 0x5442_474F_5253_4348;
const AUTHORITY_LOCK: i64 = 0x5442_474F_5241_5554;
const MIGRATION_DEADLINE: Duration = Duration::from_secs(8);

pub(super) struct CatalogBinding {
    digest: CatalogDigest,
    regions: Vec<RegionDefinition>,
    pub(super) mount_key: String,
    footprint: i32,
    reward_key: String,
    currency_key: String,
    reward_delta: i64,
    reward_origin: String,
}

impl CatalogBinding {
    pub(super) fn new(catalog: &Catalog) -> Result<Self, StorageError> {
        let ordered = ordered_regions(catalog).ok_or(StorageError::Incompatible)?;
        if ordered.len() < 2 {
            return Err(StorageError::Incompatible);
        }
        Ok(Self {
            digest: catalog.digest(),
            regions: ordered.into_iter().cloned().collect(),
            mount_key: catalog.mount().key().to_owned(),
            footprint: catalog.mount().footprint_half_extent_cm(),
            reward_key: catalog.reward().key().to_owned(),
            currency_key: catalog.reward().currency_key().to_owned(),
            reward_delta: catalog.reward().delta(),
            reward_origin: catalog.creature().region_key().to_owned(),
        })
    }

    pub(super) fn currency_key(&self) -> &str {
        &self.currency_key
    }

    pub(super) fn region_key(&self, region: RegionId) -> Option<&str> {
        let index = usize::try_from(region.get() - 1).ok()?;
        self.regions.get(index).map(RegionDefinition::key)
    }

    pub(super) fn has_region(&self, region: RegionId) -> bool {
        self.region_key(region).is_some()
    }

    pub(super) fn matches_reward(
        &self,
        digest: CatalogDigest,
        origin: RegionId,
        reward: &str,
        currency: &str,
        delta: i64,
    ) -> bool {
        self.digest == digest
            && self.region_key(origin) == Some(self.reward_origin.as_str())
            && self.reward_key == reward
            && self.currency_key == currency
            && self.reward_delta == delta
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
    let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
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
    for migration in &MIGRATIONS[applied..] {
        apply_migration(&tx, migration).await?;
    }
    verify(&tx, binding).await?;
    tx.commit().await.map_err(super::commit_failure)
}

pub(super) async fn rebind_catalog(
    config: &DatabaseConfig,
    expected: CatalogDigest,
    replacement: &Catalog,
) -> Result<(), StorageError> {
    let binding = CatalogBinding::new(replacement)?;
    let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
    timeout(
        MIGRATION_DEADLINE,
        rebind_transaction(&mut client, expected, &binding, replacement.reward()),
    )
    .await
    .map_err(|_| StorageError::UnknownOutcome)?
}

async fn rebind_transaction(
    client: &mut Client,
    expected: CatalogDigest,
    binding: &CatalogBinding,
    reward: &RewardDefinition,
) -> Result<(), StorageError> {
    let tx = offline_transaction(client).await?;
    require_current_schema(&tx).await?;
    sync_catalog_regions_for_rebind(&tx, binding, expected).await?;
    verify_stored_references(&tx, binding, reward).await?;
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
    tx.commit().await.map_err(super::commit_failure)
}

async fn offline_transaction(client: &mut Client) -> Result<Transaction<'_>, StorageError> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    // Runtime connections take the shared schema lock before the authority
    // lock. Take their exclusive equivalents in the same order.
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
    // One extra row detects any unknown trailing migration without collecting
    // an unbounded history from an incompatible database.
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
    // Validate current positions in bounded batches. Receipt coordinates
    // remain historical outcomes and do not create live placements.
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

fn durable_positive(row: &tokio_postgres::Row, column: usize) -> Result<u64, StorageError> {
    let value = row
        .try_get::<_, i64>(column)
        .map_err(|_| StorageError::Incompatible)?;
    u64::try_from(value).map_err(|_| StorageError::Incompatible)
}
