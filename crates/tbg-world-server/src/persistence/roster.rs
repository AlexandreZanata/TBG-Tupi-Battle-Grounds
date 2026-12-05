//! The owned dinosaurs of one character as individuals (ADR-0035): onboarding admission,
//! the one-time roster of characters from before ADR-0035, and the roster read at login with
//! each individual's own experience (ADR-0052).

use std::collections::BTreeMap;
use tbg_world_core::genetics::{CreatureGenetics, GENERATION_VERSION, roll_genetics};
use tbg_world_core::{MountIndividual, RosterEntry};
use tokio_postgres::{Client, GenericClient};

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

/// ADR-0052: the first ownership entry (how it entered the world) of every individual this
/// character owns that has none yet. Nothing on a schema without the history.
pub(super) async fn record_arrivals(
    client: &impl GenericClient,
    world: i64,
    id: i64,
) -> Result<(), StorageError> {
    let present: bool = client
        .query_one(
            "SELECT to_regclass('tbg_origins.mount_ownership_history') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement)?
        .get(0);
    if !present {
        return Ok(());
    }
    client
        .execute(
            "INSERT INTO tbg_origins.mount_ownership_history
                (instance_id, sequence, world_id, from_character_id, to_character_id, custody,
                 cause)
             SELECT m.instance_id, 1, m.world_id, NULL, m.owner_character_id, m.ownership,
                    m.origin
             FROM tbg_origins.mount_instances m
             WHERE m.world_id = $1 AND m.owner_character_id = $2
               AND NOT EXISTS (SELECT 1 FROM tbg_origins.mount_ownership_history h
                               WHERE h.instance_id = m.instance_id)",
            &[&world, &id],
        )
        .await
        .map_err(statement)?;
    Ok(())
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
        // ADR-0052 dropped the one-per-coat index; a coat already owned is skipped here.
        client
            .execute(
                "INSERT INTO tbg_origins.mount_instances (world_id, owner_character_id,
                    mount_content_id, origin, generation_version, vitality, strength,
                    resistance, agility, seed)
                 SELECT $1::bigint, $2::bigint, $3::text, 'legacy', $4::smallint, $5::smallint,
                        $6::smallint, $7::smallint, $8::smallint, $9::bytea
                 WHERE NOT EXISTS (
                     SELECT 1 FROM tbg_origins.mount_instances
                     WHERE world_id = $1 AND owner_character_id = $2 AND mount_content_id = $3)",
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
    record_arrivals(client, world, id).await?;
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
    pub(super) roster: Option<Vec<RosterEntry>>,
}

/// The experience PostgreSQL holds for each owned individual. A coat's primary (its lowest
/// individual) also reads its coat row: before migration 1015, or after a rollback wrote
/// there, that row is the newest value.
async fn individual_experience(
    client: &Client,
    world: i64,
    id: i64,
) -> Result<BTreeMap<i64, u32>, StorageError> {
    let present: bool = client
        .query_one(
            "SELECT to_regclass('tbg_origins.mount_instance_experience') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement)?
        .get(0);
    if !present {
        return Ok(BTreeMap::new());
    }
    let rows = client
        .query(
            "SELECT x.instance_id, x.experience FROM tbg_origins.mount_instance_experience x
             JOIN tbg_origins.mount_instances m USING (instance_id)
             WHERE m.world_id = $1 AND m.owner_character_id = $2",
            &[&world, &id],
        )
        .await
        .map_err(statement)?;
    Ok(rows
        .iter()
        .map(|row| {
            let value: i64 = row.get(1);
            (row.get(0), u32::try_from(value).unwrap_or(u32::MAX))
        })
        .collect())
}

/// Each entry's experience: its own row, and for a coat's primary the coat value too. The
/// primary is the coat's lowest individual that did not come from the ranch: the one that held
/// the coat before ADR-0052. Ranch stock is numbered when it is bred, often before a new
/// explorer's starter, so the lowest number alone would hand a bought raptor the starter's
/// legacy experience and the starter's place at login.
fn with_experience(
    rows: Vec<(String, MountIndividual, bool)>,
    individual: &BTreeMap<i64, u32>,
    starter: (&str, u32),
    stabled: &[(String, u32)],
) -> Vec<RosterEntry> {
    let mut primaries = BTreeMap::new();
    for (coat, mount, bought) in &rows {
        if !bought {
            primaries.entry(coat.clone()).or_insert(mount.instance);
        }
    }
    let coat_value = |coat: &str| {
        if coat == starter.0 {
            return starter.1;
        }
        stabled
            .iter()
            .find(|(key, _)| key == coat)
            .map_or(0, |(_, value)| *value)
    };
    rows.into_iter()
        .map(|(coat, individual_row, _)| {
            let own = i64::try_from(individual_row.instance)
                .ok()
                .and_then(|id| individual.get(&id).copied())
                .unwrap_or(0);
            let primary = primaries.get(&coat) == Some(&individual_row.instance);
            let experience = if primary {
                own.max(coat_value(&coat))
            } else {
                own
            };
            RosterEntry {
                coat,
                individual: individual_row,
                experience,
                primary,
            }
        })
        .collect()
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
                        WHERE e.mount_instance_id = m.instance_id AND e.slot = 'saddle'),
                    origin = 'ranch'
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
            row.try_get::<_, bool>(8).map_err(statement)?,
        ));
    }
    let individual = individual_experience(client, world, id).await?;
    let starter = (binding.mount_key.as_str(), character.experience);
    Ok(Loaded {
        onboarding_required: false,
        roster: Some(with_experience(roster, &individual, starter, stabled)),
    })
}
