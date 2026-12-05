//! Lazy restock (ADR-0052): under each family row lock, every whole interval elapsed since the
//! row's clock adds one freshly rolled individual until the family is at capacity; a full
//! family restarts its clock. Nothing is simulated per tick and a restart adds nothing.
use super::super::{StorageError, roster::birth_seed, schema::CatalogBinding, statement_failure};
use tbg_world_backend::content::{FamilyStatus, RanchDef, RanchFamilyDef};
use tbg_world_core::genetics::{LevelDistribution, roll_individual};
use tokio_postgres::Transaction;

pub(super) async fn run(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    ranch: &RanchDef,
) -> Result<(), StorageError> {
    // Family order is the lock order every ranch writer shares.
    for family in ranch
        .families
        .iter()
        .filter(|f| f.status == FamilyStatus::Open)
    {
        family_pass(tx, binding, ranch, family).await?;
    }
    Ok(())
}

async fn family_pass(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    ranch: &RanchDef,
    family: &RanchFamilyDef,
) -> Result<(), StorageError> {
    let interval = f64::from(family.restock_seconds);
    let Some(row) = tx
        .query_opt(
            "SELECT CASE WHEN f.next_restock_at <= clock_timestamp()
                         THEN floor(extract(epoch FROM clock_timestamp() - f.next_restock_at)
                                    ::float8 / $3::float8)::bigint + 1
                         ELSE 0 END,
                    (SELECT count(*) FROM tbg_origins.ranch_stock s
                     WHERE s.world_id = 1 AND s.ranch_id = $1 AND s.family = $2
                       AND s.state = 'listed')
             FROM tbg_origins.ranch_families f
             WHERE f.world_id = 1 AND f.ranch_id = $1 AND f.family = $2
             FOR UPDATE",
            &[&ranch.id, &family.family, &interval],
        )
        .await
        .map_err(statement_failure)?
    else {
        // The seed binds every open family at migrate; a missing row means a stale schema.
        return Err(StorageError::Incompatible);
    };
    let due: i64 = row.get(0);
    let listed: i64 = row.get(1);
    if due == 0 {
        return Ok(());
    }
    let room = (i64::from(family.capacity) - listed).max(0);
    let added = due.min(room);
    for _ in 0..added {
        list_new(tx, binding, ranch, family).await?;
    }
    // A family that reached capacity waits a full interval from now; otherwise the clock
    // advances by exactly the intervals it consumed, keeping the remainder.
    let full = listed + added >= i64::from(family.capacity);
    let consumed = added as f64;
    tx.execute(
        "UPDATE tbg_origins.ranch_families
         SET next_restock_at = CASE
                 WHEN $4 THEN clock_timestamp() + make_interval(secs => $3::float8)
                 ELSE next_restock_at + make_interval(secs => $3::float8 * $5::float8) END,
             generated = generated + $6,
             revision = revision + (($6 > 0)::int)
         WHERE world_id = 1 AND ranch_id = $1 AND family = $2",
        &[
            &ranch.id,
            &family.family,
            &interval,
            &full,
            &consumed,
            &added,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

/// Roll one individual once, from a fresh private seed, and list it in the first free exhibit
/// slot of its family (or the paddock). Genes are stored; nothing ever rolls them again.
pub(super) async fn list_new(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    ranch: &RanchDef,
    family: &RanchFamilyDef,
) -> Result<i64, StorageError> {
    let growth = binding.growth().ok_or(StorageError::Incompatible)?;
    let seed = birth_seed()?;
    let levels = LevelDistribution::Weighted {
        levels: family.levels.clone(),
    };
    let individual = roll_individual(&seed, &levels);
    let coat = family
        .coats
        .get(usize::from(seed[31]) % family.coats.len().max(1))
        .ok_or(StorageError::Incompatible)?;
    let ladder = growth.ladder();
    let experience: u64 = (1..individual.level)
        .map(|level| ladder.to_next(level))
        .sum();
    let experience = i64::try_from(experience.min(u64::from(u32::MAX))).unwrap_or(0);
    let genes = individual.genetics;
    let instance: i64 = tx
        .query_one(
            "INSERT INTO tbg_origins.mount_instances (world_id, owner_character_id,
                 mount_content_id, origin, generation_version, vitality, strength, resistance,
                 agility, seed, ownership)
             VALUES (1, NULL, $1, 'ranch', $2, $3, $4, $5, $6, $7, 'stocked')
             RETURNING instance_id",
            &[
                coat,
                &i16::try_from(individual.version).unwrap_or(1),
                &i16::from(genes.vitality),
                &i16::from(genes.strength),
                &i16::from(genes.resistance),
                &i16::from(genes.agility),
                &&seed[..],
            ],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    if experience > 0 {
        tx.execute(
            "INSERT INTO tbg_origins.mount_instance_experience (instance_id, world_id, experience)
             VALUES ($1, 1, $2)",
            &[&instance, &experience],
        )
        .await
        .map_err(statement_failure)?;
    }
    let slots = binding.exhibit_slots(&ranch.id, &family.family);
    tx.execute(
        "INSERT INTO tbg_origins.ranch_stock (instance_id, world_id, ranch_id, family, slot_id,
             state)
         VALUES ($1, 1, $2, $3, (
             SELECT free.slot FROM unnest($4::text[]) WITH ORDINALITY AS free(slot, place)
             WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.ranch_stock s
                 WHERE s.world_id = 1 AND s.ranch_id = $2 AND s.state = 'listed'
                   AND s.slot_id = free.slot)
             ORDER BY free.place LIMIT 1), 'listed')",
        &[&instance, &ranch.id, &family.family, &slots],
    )
    .await
    .map_err(statement_failure)?;
    tx.execute(
        "INSERT INTO tbg_origins.mount_ownership_history (instance_id, sequence, world_id,
             from_character_id, to_character_id, custody, cause)
         VALUES ($1, 1, 1, NULL, NULL, 'stocked', 'ranch_stock')",
        &[&instance],
    )
    .await
    .map_err(statement_failure)?;
    Ok(instance)
}
