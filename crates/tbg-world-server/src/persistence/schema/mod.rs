//! Durable catalog binding and PostgreSQL authority / advisory lock admission.

mod migration;

use std::time::Duration;

use tbg_world_core::content::{Catalog, CatalogDigest, RegionDefinition};
use tbg_world_core::{Position, RegionId, WorldId};
use tokio::time::timeout;
use tokio_postgres::Client;

use super::StorageError;
use crate::catalog::ordered_regions;

pub(super) use migration::{migrate, rebind_catalog};

pub(super) const MIGRATION_LOCK: i64 = 0x5442_474F_5253_4348;
pub(super) const AUTHORITY_LOCK: i64 = 0x5442_474F_5241_5554;
pub(super) const MIGRATION_DEADLINE: Duration = Duration::from_secs(8);

pub(in crate::persistence) struct CatalogBinding {
    pub(super) digest: CatalogDigest,
    pub(super) regions: Vec<RegionDefinition>,
    pub(in crate::persistence) mount_key: String,
    footprint: i32,
    reward_key: String,
    currency_key: String,
    reward_delta: i64,
    reward_origin: String,
}

impl CatalogBinding {
    pub(in crate::persistence) fn new(catalog: &Catalog) -> Result<Self, StorageError> {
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

    pub(in crate::persistence) fn currency_key(&self) -> &str {
        &self.currency_key
    }

    pub(in crate::persistence) fn region_key(&self, region: RegionId) -> Option<&str> {
        let index = usize::try_from(region.get() - 1).ok()?;
        self.regions.get(index).map(RegionDefinition::key)
    }

    pub(in crate::persistence) fn has_region(&self, region: RegionId) -> bool {
        self.region_key(region).is_some()
    }

    pub(in crate::persistence) fn matches_reward(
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

    pub(in crate::persistence) fn capital_spawn_for(
        &self,
        character: tbg_world_core::CharacterId,
    ) -> Position {
        self.regions[0].spawn_position_for(character)
    }

    pub(in crate::persistence) fn validate_placement(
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

/// The session holds a shared migration lock until its writer connection closes.
pub(in crate::persistence) async fn admit_runtime(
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
        migration::verify(client, binding).await?;
        Ok(())
    })
    .await
    .map_err(|_| StorageError::Unavailable)?
}

/// The connection holding this lock is the only checkpoint writer.
pub(in crate::persistence) async fn admit_authority(client: &Client) -> Result<(), StorageError> {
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

pub(in crate::persistence) async fn release_authority(client: &Client) -> bool {
    client
        .query_one("SELECT pg_advisory_unlock($1)", &[&AUTHORITY_LOCK])
        .await
        .ok()
        .and_then(|row| row.try_get(0).ok())
        == Some(true)
}

pub(super) fn durable_positive(
    row: &tokio_postgres::Row,
    column: usize,
) -> Result<u64, StorageError> {
    let value = row
        .try_get::<_, i64>(column)
        .map_err(|_| StorageError::Incompatible)?;
    u64::try_from(value).map_err(|_| StorageError::Incompatible)
}
