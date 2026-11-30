//! Revision-guarded writes of authoritative locations.

use tbg_world_core::{CharacterId, CharacterRevision, Position, RegionId, WorldId};
use tokio_postgres::Client;

use super::schema::CatalogBinding;
use super::{StorageError, commit_failure};

#[derive(Clone, Copy, Debug)]
pub struct Checkpoint {
    pub world: WorldId,
    pub character: CharacterId,
    pub region: RegionId,
    pub expected_revision: CharacterRevision,
    pub position: Position,
}

pub(super) struct PreparedCheckpoint {
    world: i64,
    character: i64,
    region: i64,
    revision: i64,
    next_revision: i64,
    position: Position,
}

impl PreparedCheckpoint {
    pub(super) fn new(value: Checkpoint, binding: &CatalogBinding) -> Result<Self, StorageError> {
        binding.validate_placement(value.world, value.region, value.position)?;
        let next_revision = value
            .expected_revision
            .checked_next()
            .ok_or(StorageError::InvalidPlacement)?;
        Ok(Self {
            world: bigint(value.world.get())?,
            character: bigint(value.character.get())?,
            region: bigint(value.region.get())?,
            revision: bigint(value.expected_revision.get())?,
            next_revision: bigint(next_revision.get())?,
            position: value.position,
        })
    }
}

fn bigint(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::InvalidPlacement)
}

pub(super) async fn commit(
    client: &mut Client,
    value: PreparedCheckpoint,
) -> Result<CharacterRevision, StorageError> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.character_locations
         SET x_cm = $5, z_cm = $6, character_revision = $7, checkpoint_at = clock_timestamp()
         WHERE world_id = $1 AND character_id = $2
           AND region_id = $3 AND character_revision = $4",
            &[
                &value.world,
                &value.character,
                &value.region,
                &value.revision,
                &value.position.x_cm,
                &value.position.z_cm,
                &value.next_revision,
            ],
        )
        .await
        .map_err(|_| StorageError::Unavailable)?;
    if updated != 1 {
        return Err(StorageError::Conflict);
    }

    let revision = u64::try_from(value.next_revision)
        .ok()
        .and_then(CharacterRevision::new)
        .ok_or(StorageError::Incompatible)?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(revision)
}
