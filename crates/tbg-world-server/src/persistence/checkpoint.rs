//! Revision-guarded writes of authoritative locations.

use tbg_world_core::{CharacterId, CharacterRevision, Position, RegionId, WorldId};
use tokio_postgres::{Client, GenericClient};

use super::schema::CatalogBinding;
use super::{
    StorageError, StoredCharacter, commit_failure, identity::read_character, statement_failure,
};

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
    destination: i64,
    revision: i64,
    next_revision: i64,
    position: Position,
}

impl PreparedCheckpoint {
    pub(super) fn new(
        value: Checkpoint,
        destination: RegionId,
        binding: &CatalogBinding,
    ) -> Result<Self, StorageError> {
        binding.validate_placement(value.world, destination, value.position)?;
        let next_revision = value
            .expected_revision
            .checked_next()
            .ok_or(StorageError::InvalidPlacement)?;
        Ok(Self {
            world: bigint(value.world.get())?,
            character: bigint(value.character.get())?,
            region: bigint(value.region.get())?,
            destination: bigint(destination.get())?,
            revision: bigint(value.expected_revision.get())?,
            next_revision: bigint(next_revision.get())?,
            position: value.position,
        })
    }
}

pub(super) fn bigint(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::InvalidPlacement)
}

pub(super) async fn commit(
    client: &mut Client,
    value: PreparedCheckpoint,
) -> Result<CharacterRevision, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.character_locations
         SET region_id = $8, x_cm = $5, z_cm = $6, character_revision = $7, checkpoint_at = clock_timestamp()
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
                &value.destination,
            ],
        )
        .await
        .map_err(statement_failure)?;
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

/// Runs on the same authority writer, after any prior work on this location.
pub(super) async fn load(
    client: &(impl GenericClient + Sync),
    binding: &CatalogBinding,
    world: i64,
    character: i64,
) -> Result<StoredCharacter, StorageError> {
    let starter = super::identity::STARTER_EXPERIENCE;
    let row = client
        .query_opt(
            &format!(
                "SELECT location.world_id, location.character_id, location.region_id,
                    location.character_revision, location.x_cm, location.z_cm,
                    c.mount_content_id, {starter}
             FROM tbg_origins.character_locations location
             JOIN tbg_origins.characters c
               ON c.world_id = location.world_id AND c.character_id = location.character_id
             WHERE location.world_id = $1 AND location.character_id = $2
             FOR UPDATE OF location"
            ),
            &[&world, &character],
        )
        .await
        .map_err(statement_failure)?
        .ok_or(StorageError::Conflict)?;
    read_character(&row, binding)
}

/// ADR-0031: a monotonic write of one mount's experience. The starter mount's
/// value is also kept where readers found it before this rule.
/// ADR-0052: an individual's experience lands on its own row; the primary individual of a
/// coat (its lowest) also mirrors the coat row, so a rollback keeps every value. Before
/// migration 1015 there is no individual row and every individual is its coat's primary.
pub(super) async fn record_experience(
    client: &Client,
    starter: &str,
    world: i64,
    character: i64,
    mount: &tbg_world_core::MountLedger,
    experience: i64,
) -> Result<(), StorageError> {
    use tbg_world_core::MountLedger;
    let coat = match mount {
        MountLedger::Coat(coat) => coat.as_str(),
        MountLedger::Instance { id, coat, primary } => {
            let individual = i64::try_from(*id).map_err(|_| StorageError::Incompatible)?;
            let stored =
                record_individual(client, world, character, individual, experience).await?;
            if stored && !primary {
                return Ok(());
            }
            coat.as_str()
        }
    };
    record_coat_experience(client, starter, world, character, coat, experience).await
}

/// False on a schema without individual experience rows.
async fn record_individual(
    client: &Client,
    world: i64,
    character: i64,
    individual: i64,
    experience: i64,
) -> Result<bool, StorageError> {
    let present: bool = client
        .query_one(
            "SELECT to_regclass('tbg_origins.mount_instance_experience') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if !present {
        return Ok(false);
    }
    // Only an individual this character owns; a sold or foreign id writes nothing.
    let saved = client
        .execute(
            "INSERT INTO tbg_origins.mount_instance_experience (instance_id, world_id, experience)
             SELECT m.instance_id, m.world_id, $4 FROM tbg_origins.mount_instances m
             WHERE m.instance_id = $3 AND m.world_id = $1 AND m.owner_character_id = $2
             ON CONFLICT (instance_id) DO UPDATE
               SET experience = GREATEST(tbg_origins.mount_instance_experience.experience,
                                         EXCLUDED.experience)",
            &[&world, &character, &individual, &experience],
        )
        .await
        .map_err(statement_failure)?;
    if saved != 1 {
        return Err(StorageError::Conflict);
    }
    Ok(true)
}

async fn record_coat_experience(
    client: &Client,
    starter: &str,
    world: i64,
    character: i64,
    mount: &str,
    experience: i64,
) -> Result<(), StorageError> {
    let saved = client
        .execute(
            "INSERT INTO tbg_origins.mount_experience
                 (world_id, character_id, mount_content_id, experience)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (world_id, character_id, mount_content_id) DO UPDATE
               SET experience = GREATEST(tbg_origins.mount_experience.experience,
                                         EXCLUDED.experience)",
            &[&world, &character, &mount, &experience],
        )
        .await
        .map_err(statement_failure)?;
    if saved != 1 {
        return Err(StorageError::Conflict);
    }
    if mount != starter {
        return Ok(());
    }
    record_starter_experience(client, world, character, experience).await
}

/// ADR-0024 / BE25 Decision 2: writes to `character_progression.xp` when backend
/// schema `1004+` is installed, keeping `character_locations.experience` for preview-only DBs.
async fn record_starter_experience(
    client: &Client,
    world: i64,
    character: i64,
    experience: i64,
) -> Result<(), StorageError> {
    let has_progression: bool = client
        .query_one(
            "SELECT to_regclass('tbg_origins.character_progression') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .try_get(0)
        .map_err(|_| StorageError::Incompatible)?;
    if has_progression {
        let updated = client
            .execute(
                "INSERT INTO tbg_origins.character_progression
                     (world_id, character_id, level, xp, active_mount_id, respawn_region_content_id)
                 VALUES ($1, $2, 1, $3, 'raptor_forest', 'capital')
                 ON CONFLICT (world_id, character_id) DO UPDATE
                   SET xp = GREATEST(tbg_origins.character_progression.xp, EXCLUDED.xp),
                       updated_at = clock_timestamp()",
                &[&world, &character, &experience],
            )
            .await
            .map_err(statement_failure)?;
        if updated != 1 {
            return Err(StorageError::Conflict);
        }
        return Ok(());
    }
    let updated = client
        .execute(
            "UPDATE tbg_origins.character_locations
             SET experience = GREATEST(experience, $3)
             WHERE world_id = $1 AND character_id = $2",
            &[&world, &character, &experience],
        )
        .await
        .map_err(statement_failure)?;
    if updated != 1 {
        return Err(StorageError::Conflict);
    }
    Ok(())
}
