//! Provision climate identity offline and load its durable clock under runtime authority.

use std::time::{SystemTime, UNIX_EPOCH};

use tbg_world_core::{
    WorldId,
    climate::{ClimateConfig, ClockAnchor},
};
use tokio_postgres::{GenericClient, Row, Transaction};

use super::{StorageError, checkpoint::bigint};

/// Climate state contains a private seed and stays off the wire and out of logs.
#[derive(Clone, Copy)]
pub(crate) struct ClimateRecord {
    pub world: WorldId,
    pub seed: u64,
    pub world_epoch_utc_ms: i64,
    pub clock: ClockAnchor,
    algorithm_version: u16,
    config_revision: u32,
}

impl ClimateRecord {
    pub(crate) fn initial(
        world: WorldId,
        seed: u64,
        now: i64,
        config: &ClimateConfig,
    ) -> Option<Self> {
        Some(Self {
            world,
            seed,
            world_epoch_utc_ms: now,
            clock: ClockAnchor::new(
                now,
                config.initial_phase_virtual_ms(),
                config.day_duration_ms(),
            )?,
            algorithm_version: config.algorithm_version(),
            config_revision: config.revision(),
        })
    }

    fn from_row(world: WorldId, row: Row) -> Option<Self> {
        let seed = row.try_get::<_, &[u8]>(0).ok()?.try_into().ok()?;
        let world_epoch_utc_ms = row.try_get(1).ok()?;
        let clock_epoch_utc_ms = row.try_get(2).ok()?;
        if world_epoch_utc_ms < 0 || clock_epoch_utc_ms < world_epoch_utc_ms {
            return None;
        }
        Some(Self {
            world,
            seed: u64::from_le_bytes(seed),
            world_epoch_utc_ms,
            clock: ClockAnchor::new(
                clock_epoch_utc_ms,
                u64::try_from(row.try_get::<_, i64>(3).ok()?).ok()?,
                u64::try_from(row.try_get::<_, i32>(4).ok()?).ok()?,
            )?,
            algorithm_version: u16::try_from(row.try_get::<_, i32>(5).ok()?).ok()?,
            config_revision: u32::try_from(row.try_get::<_, i64>(6).ok()?).ok()?,
        })
    }

    fn matches(self, config: &ClimateConfig) -> bool {
        self.clock.day_duration_ms() == config.day_duration_ms()
            && self.algorithm_version == config.algorithm_version()
            && self.config_revision == config.revision()
    }

    fn update(self, config: &ClimateConfig, now: i64) -> Option<Self> {
        let clock = if self.clock.day_duration_ms() == config.day_duration_ms() {
            self.clock
        } else {
            self.clock
                .reanchor(now.max(self.clock.epoch_utc_ms()), config.day_duration_ms())?
        };
        Some(Self {
            clock,
            algorithm_version: config.algorithm_version(),
            config_revision: config.revision(),
            ..self
        })
    }
}

pub(crate) fn utc_ms(at: SystemTime) -> Option<i64> {
    i64::try_from(at.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()
}

async fn read(
    client: &(impl GenericClient + Sync),
    world: WorldId,
) -> Result<Option<ClimateRecord>, StorageError> {
    let row = client
        .query_opt(
            "SELECT climate_seed, world_epoch_utc_ms, clock_epoch_utc_ms, clock_phase_virtual_ms,
                    day_duration_ms, algorithm_version, config_revision
               FROM tbg_origins.world_climate WHERE world_id = $1",
            &[&bigint(world.get())?],
        )
        .await
        .map_err(|_| StorageError::Incompatible)?;
    row.map(|row| ClimateRecord::from_row(world, row).ok_or(StorageError::Incompatible))
        .transpose()
}

pub(super) async fn load(
    client: &(impl GenericClient + Sync),
    world: WorldId,
    config: &ClimateConfig,
) -> Result<ClimateRecord, StorageError> {
    read(client, world)
        .await?
        .filter(|record| record.matches(config))
        .ok_or(StorageError::Incompatible)
}

/// The offline migration lock covers the existence check and creation together.
pub(in crate::persistence) async fn configure(
    tx: &Transaction<'_>,
    world: WorldId,
    config: Option<&ClimateConfig>,
) -> Result<(), StorageError> {
    let Some(config) = config else {
        return Ok(());
    };
    let now = utc_ms(SystemTime::now()).ok_or(StorageError::Unavailable)?;
    let record = match read(tx, world).await? {
        Some(record) if record.matches(config) => return Ok(()),
        Some(record) => record
            .update(config, now)
            .ok_or(StorageError::Incompatible)?,
        None => {
            let seed = getrandom::u64().map_err(|_| StorageError::Unavailable)?;
            ClimateRecord::initial(world, seed, now, config).ok_or(StorageError::Incompatible)?
        }
    };
    let phase =
        i64::try_from(record.clock.phase_virtual_ms()).map_err(|_| StorageError::Incompatible)?;
    let duration =
        i32::try_from(record.clock.day_duration_ms()).map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.world_climate (
            world_id, climate_seed, world_epoch_utc_ms, clock_epoch_utc_ms,
            clock_phase_virtual_ms, day_duration_ms, algorithm_version, config_revision
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (world_id) DO UPDATE SET
            clock_epoch_utc_ms = EXCLUDED.clock_epoch_utc_ms,
            clock_phase_virtual_ms = EXCLUDED.clock_phase_virtual_ms,
            day_duration_ms = EXCLUDED.day_duration_ms,
            algorithm_version = EXCLUDED.algorithm_version,
            config_revision = EXCLUDED.config_revision",
        &[
            &bigint(record.world.get())?,
            &&record.seed.to_le_bytes()[..],
            &record.world_epoch_utc_ms,
            &record.clock.epoch_utc_ms(),
            &phase,
            &duration,
            &i32::from(record.algorithm_version),
            &i64::from(record.config_revision),
        ],
    )
    .await
    .map_err(|_| StorageError::Unavailable)?;
    Ok(())
}
