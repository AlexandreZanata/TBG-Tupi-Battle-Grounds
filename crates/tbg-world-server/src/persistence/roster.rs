//! The owned dinosaurs of one character as individuals (ADR-0035): onboarding admission,
//! the one-time roster of characters from before ADR-0035, and the roster read at login.

use tbg_world_core::MountIndividual;
use tbg_world_core::genetics::{CreatureGenetics, GENERATION_VERSION, roll_genetics};
use tokio_postgres::Client;

use super::StorageError;
use super::identity::StoredCharacter;
use super::schema::CatalogBinding;

/// The catalog allows 16 stable mounts plus the starter line.
const MAX_ROSTER: i64 = 32;

/// A fresh 256-bit secret from the operating system: never predictable and never sent.
pub(super) fn birth_seed() -> Result<[u8; 32], StorageError> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|_| StorageError::Unavailable)?;
    Ok(seed)
}

fn statement(_: tokio_postgres::Error) -> StorageError {
    StorageError::Unavailable
}

/// Give a character from before ADR-0035 each coat it owned as an individual, once.
async fn materialize_legacy(
    client: &Client,
    binding: &CatalogBinding,
    character: &StoredCharacter,
    stabled: &[(String, u32)],
) -> Result<(), StorageError> {
    let world = i64::try_from(character.world.get()).map_err(|_| StorageError::Incompatible)?;
    let id = i64::try_from(character.character.get()).map_err(|_| StorageError::Incompatible)?;
    let coats = std::iter::once(binding.mount_key.as_str())
        .chain(stabled.iter().map(|(key, _)| key.as_str()))
        .filter(|key| binding.owns_coat(key));
    for coat in coats {
        let seed = birth_seed()?;
        let genes = roll_genetics(&seed);
        client
            .execute(
                "INSERT INTO tbg_origins.mount_instances (world_id, owner_character_id,
                    mount_content_id, origin, generation_version, vitality, strength,
                    resistance, agility, seed)
                 VALUES ($1, $2, $3, 'legacy', $4, $5, $6, $7, $8, $9)
                 ON CONFLICT DO NOTHING",
                &[
                    &world,
                    &id,
                    &coat,
                    &i16::try_from(GENERATION_VERSION).unwrap_or(1),
                    &i16::from(genes.vitality),
                    &i16::from(genes.strength),
                    &i16::from(genes.resistance),
                    &i16::from(genes.agility),
                    &&seed[..],
                ],
            )
            .await
            .map_err(statement)?;
    }
    client
        .execute(
            "UPDATE tbg_origins.character_onboarding SET legacy_roster_at = clock_timestamp()
             WHERE world_id = $1 AND character_id = $2 AND legacy_roster_at IS NULL",
            &[&world, &id],
        )
        .await
        .map_err(statement)?;
    Ok(())
}

/// What login learns about a character's dinosaurs.
pub(super) struct Loaded {
    /// The explorer has not completed onboarding: the session is valid, the world is not.
    pub(super) onboarding_required: bool,
    pub(super) roster: Option<Vec<(String, MountIndividual)>>,
}

/// The character's dinosaurs. A character without an onboarding row is a development
/// credential and keeps the legacy coats.
pub(super) async fn load(
    client: &Client,
    binding: &CatalogBinding,
    character: &StoredCharacter,
    stabled: &[(String, u32)],
) -> Result<Loaded, StorageError> {
    if !binding.has_genetics() {
        return Ok(Loaded {
            onboarding_required: false,
            roster: None,
        });
    }
    let world = i64::try_from(character.world.get()).map_err(|_| StorageError::Incompatible)?;
    let id = i64::try_from(character.character.get()).map_err(|_| StorageError::Incompatible)?;
    client
        .execute(
            "INSERT INTO tbg_origins.character_onboarding
                (world_id, character_id, state, config_version, completed_at)
             VALUES ($1, $2, 'completed', 0, clock_timestamp()) ON CONFLICT DO NOTHING",
            &[&world, &id],
        )
        .await
        .map_err(statement)?;
    let row = client
        .query_one(
            "SELECT state, config_version, legacy_roster_at IS NULL AS pending
             FROM tbg_origins.character_onboarding WHERE world_id = $1 AND character_id = $2",
            &[&world, &id],
        )
        .await
        .map_err(statement)?;
    let state: &str = row.try_get(0).map_err(statement)?;
    if state != "completed" {
        return Ok(Loaded {
            onboarding_required: true,
            roster: Some(Vec::new()),
        });
    }
    let version: i16 = row.try_get(1).map_err(statement)?;
    if version == 0 && row.try_get::<_, bool>(2).map_err(statement)? {
        materialize_legacy(client, binding, character, stabled).await?;
    }
    let rows = client
        .query(
            "SELECT mount_content_id, instance_id, generation_version,
                    vitality, strength, resistance, agility,
                    saddle_item_id IS NOT NULL OR EXISTS (
                        SELECT 1 FROM tbg_origins.mount_equipment e
                        WHERE e.mount_instance_id = m.instance_id AND e.slot = 'saddle')
             FROM tbg_origins.mount_instances m
             WHERE world_id = $1 AND owner_character_id = $2
               AND ownership IN ('owned', 'stabled')
             ORDER BY instance_id LIMIT $3",
            &[&world, &id, &MAX_ROSTER],
        )
        .await
        .map_err(statement)?;
    let gene = |row: &tokio_postgres::Row, index| {
        row.try_get::<_, i16>(index)
            .ok()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(StorageError::Incompatible)
    };
    let mut roster = Vec::with_capacity(rows.len());
    for row in &rows {
        let genetics =
            CreatureGenetics::new(gene(row, 3)?, gene(row, 4)?, gene(row, 5)?, gene(row, 6)?)
                .ok_or(StorageError::Incompatible)?;
        let instance = row
            .try_get::<_, i64>(1)
            .ok()
            .and_then(|value| u64::try_from(value).ok())
            .ok_or(StorageError::Incompatible)?;
        let generation_version = row
            .try_get::<_, i16>(2)
            .ok()
            .and_then(|value| u16::try_from(value).ok())
            .ok_or(StorageError::Incompatible)?;
        roster.push((
            row.try_get::<_, String>(0).map_err(statement)?,
            MountIndividual {
                instance,
                genetics,
                generation_version,
                saddled: row.try_get(7).map_err(statement)?,
            },
        ));
    }
    Ok(Loaded {
        onboarding_required: false,
        roster: Some(roster),
    })
}
