//! Durable catalog binding and PostgreSQL authority / advisory lock admission.

mod migration;

use std::time::Duration;

use tbg_world_core::content::{Catalog, CatalogDigest, RegionDefinition};
use tbg_world_core::{Position, RegionId, WorldId};
use tokio::time::timeout;
use tokio_postgres::Client;

use super::StorageError;

pub(super) use migration::{migrate, rebind_catalog};

pub(super) const MIGRATION_LOCK: i64 = 0x5442_474F_5253_4348;
pub(super) const AUTHORITY_LOCK: i64 = 0x5442_474F_5241_5554;
pub(super) const MIGRATION_DEADLINE: Duration = Duration::from_secs(8);

pub(in crate::persistence) struct CatalogBinding {
    pub(super) digest: CatalogDigest,
    /// The content revision recorded with every issuance (ADR-0036).
    revision: u32,
    pub(super) regions: Vec<RegionDefinition>,
    pub(in crate::persistence) mount_key: String,
    footprint: i32,
    reward_key: String,
    currency_key: String,
    reward_delta: i64,
    reward_origin: String,
    /// ADR-0035: the owned-dinosaur growth rules and onboarding starters (revision 15+).
    growth: Option<tbg_world_core::MountGrowth>,
    onboarding: Option<OnboardingBinding>,
    /// ADR-0047: the identifier counts a stored recipe must fall under (revision 17+).
    appearance: Option<tbg_world_core::AppearanceLimits>,
}

/// The starters a new explorer may choose, resolved against the catalog.
pub(in crate::persistence) struct OnboardingBinding {
    pub(in crate::persistence) version: i16,
    /// Enabled starter species with the saddle each is born wearing (ADR-0049).
    pub(in crate::persistence) mounts: Vec<(String, Option<String>)>,
    /// Enabled starter weapons with their catalog ordinal (the carried-weapon bit).
    pub(in crate::persistence) weapons: Vec<(String, u8)>,
}

impl OnboardingBinding {
    fn new(catalog: &Catalog) -> Option<Self> {
        let onboarding = catalog.onboarding()?;
        let weapons = catalog.mount().weapons();
        // Catalogues before revision 18 name one saddle among the starter items for every species.
        let shared_saddle = onboarding
            .starter_items()
            .iter()
            .map(|item| item.item())
            .find(|item| item.ends_with("_saddle"));
        Some(Self {
            version: i16::try_from(onboarding.version()).ok()?,
            mounts: onboarding
                .starter_mounts()
                .map(|starter| {
                    let saddle = starter.saddle().or(shared_saddle).map(str::to_owned);
                    (starter.mount().to_owned(), saddle)
                })
                .collect(),
            weapons: onboarding
                .starter_weapons()
                .filter_map(|starter| {
                    let ordinal = weapons.iter().position(|w| w.key() == starter.weapon())?;
                    Some((starter.weapon().to_owned(), u8::try_from(ordinal).ok()?))
                })
                .collect(),
        })
    }
}

impl CatalogBinding {
    pub(in crate::persistence) fn new(catalog: &Catalog) -> Result<Self, StorageError> {
        let ordered = catalog.ordered_regions();
        if ordered.len() < 2 {
            return Err(StorageError::Incompatible);
        }
        Ok(Self {
            digest: catalog.digest(),
            revision: catalog.revision(),
            regions: ordered.to_vec(),
            mount_key: catalog.mount().key().to_owned(),
            footprint: catalog.mount().footprint_half_extent_cm(),
            reward_key: catalog.reward().key().to_owned(),
            currency_key: catalog.reward().currency_key().to_owned(),
            reward_delta: catalog.reward().delta(),
            reward_origin: catalog.creature().region_key().to_owned(),
            growth: tbg_world_core::MountGrowth::from_catalog(catalog),
            onboarding: OnboardingBinding::new(catalog),
            appearance: catalog.appearance().map(|appearance| appearance.limits()),
        })
    }

    pub(in crate::persistence) fn appearance_limits(
        &self,
    ) -> Option<&tbg_world_core::AppearanceLimits> {
        self.appearance.as_ref()
    }

    pub(in crate::persistence) fn has_genetics(&self) -> bool {
        self.growth.is_some() && self.onboarding.is_some()
    }

    pub(in crate::persistence) fn owns_coat(&self, key: &str) -> bool {
        self.growth
            .as_ref()
            .is_some_and(|growth| growth.owns_coat(key))
    }

    /// ADR-0052: the open exhibit slots of `family` at the ranch counter `service`, in
    /// catalog order. A listed animal takes the first free one.
    pub(in crate::persistence) fn exhibit_slots(&self, service: &str, family: &str) -> Vec<String> {
        use tbg_world_core::content::{PenPurpose, PenStatus};
        self.regions
            .iter()
            .filter_map(RegionDefinition::ranch)
            .filter(|ranch| ranch.service_key() == service)
            .flat_map(|ranch| ranch.pens())
            .filter(|pen| {
                pen.family().is_some_and(|f| f.key() == family)
                    && pen.purpose() == PenPurpose::Exhibit
                    && pen.status() == PenStatus::Open
            })
            .flat_map(|pen| pen.slots())
            .map(|slot| slot.key().to_owned())
            .collect()
    }

    pub(in crate::persistence) fn growth(&self) -> Option<&tbg_world_core::MountGrowth> {
        self.growth.as_ref()
    }

    pub(in crate::persistence) fn onboarding(&self) -> Option<&OnboardingBinding> {
        self.onboarding.as_ref()
    }

    pub(in crate::persistence) fn revision(&self) -> u32 {
        self.revision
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

    /// ADR-0067 C-E01: a new explorer starts in the beginners' city when the catalog has one;
    /// returns the region id and the deterministic spawn there.
    pub(in crate::persistence) fn beginners_spawn_for(
        &self,
        character: tbg_world_core::CharacterId,
    ) -> Option<(i64, Position)> {
        let index = self
            .regions
            .iter()
            .position(|region| region.key() == "beginners-city")?;
        let id = i64::try_from(index).ok()?.checked_add(1)?;
        Some((id, self.regions[index].spawn_position_for(character)))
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
