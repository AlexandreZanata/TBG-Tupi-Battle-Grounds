//! Read durable per-individual mount styles, unlocked skin collections, and cosmetic tokens.

use tokio_postgres::{Client, GenericClient, Transaction, error::SqlState};

use super::{BagItem, MountState, StorageError, statement_failure};

const SELECT_STATE: &str = "SELECT s.mount_instance_id, s.revision, s.skin_id, s.saddle_skin_id
     FROM tbg_origins.mount_instance_styles s
     JOIN tbg_origins.mount_instances m ON m.instance_id = s.mount_instance_id
     WHERE s.world_id = 1 AND m.world_id = 1 AND m.owner_character_id = $1
       AND m.ownership IN ('owned', 'stabled')
       AND ($2::bigint IS NULL OR s.mount_instance_id = $2)
     ORDER BY s.mount_instance_id LIMIT 128";

pub(super) async fn load_all(client: &Client, actor: i64) -> Result<Vec<MountState>, StorageError> {
    match states(client, actor, None).await {
        Ok(states) => Ok(states),
        Err(QueryError::BeforeMigration) => Ok(Vec::new()),
        Err(QueryError::Failed(error)) => Err(error),
    }
}

pub(super) async fn one(
    tx: &Transaction<'_>,
    actor: i64,
    mount_instance_id: i64,
) -> Result<Option<MountState>, StorageError> {
    states(tx, actor, Some(mount_instance_id))
        .await
        .map(|states| states.into_iter().next())
        .map_err(|error| match error {
            QueryError::BeforeMigration => StorageError::Unavailable,
            QueryError::Failed(error) => error,
        })
}

pub(super) async fn owns_individual(
    tx: &Transaction<'_>,
    actor: i64,
    mount_instance_id: i64,
) -> Result<bool, StorageError> {
    Ok(tx
        .query_opt(
            "SELECT 1 FROM tbg_origins.mount_instances
             WHERE world_id = 1 AND instance_id = $1 AND owner_character_id = $2
               AND ownership IN ('owned', 'stabled')",
            &[&mount_instance_id, &actor],
        )
        .await
        .map_err(statement_failure)?
        .is_some())
}

enum QueryError {
    BeforeMigration,
    Failed(StorageError),
}

async fn states(
    client: &impl GenericClient,
    actor: i64,
    mount_instance_id: Option<i64>,
) -> Result<Vec<MountState>, QueryError> {
    let rows = client
        .query(SELECT_STATE, &[&actor, &mount_instance_id])
        .await
        .map_err(|error| {
            if error.code() == Some(&SqlState::UNDEFINED_TABLE) {
                QueryError::BeforeMigration
            } else {
                QueryError::Failed(statement_failure(error))
            }
        })?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        let mount_instance_id = u64::try_from(row.get::<_, i64>(0))
            .map_err(|_| QueryError::Failed(StorageError::Incompatible))?;
        let revision = u64::try_from(row.get::<_, i64>(1))
            .map_err(|_| QueryError::Failed(StorageError::Incompatible))?;
        result.push(MountState {
            mount_instance_id,
            revision,
            skin: row.get(2),
            saddle_skin: row.get(3),
        });
    }
    Ok(result)
}

pub(super) async fn collection(
    tx: &Transaction<'_>,
    actor: i64,
) -> Result<Vec<String>, StorageError> {
    let rows = tx
        .query(
            "SELECT skin_id FROM tbg_origins.mount_unlocked_skins
             WHERE world_id = 1 AND character_id = $1 ORDER BY skin_id LIMIT 512",
            &[&actor],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows.into_iter().map(|row| row.get(0)).collect())
}

pub(super) async fn bag(tx: &Transaction<'_>, actor: i64) -> Result<Vec<BagItem>, StorageError> {
    let rows = tx
        .query(
            "SELECT item_id, quantity - reserved_qty
             FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1
               AND instance_id IS NULL AND quantity > reserved_qty
             ORDER BY slot_index LIMIT 60",
            &[&actor],
        )
        .await
        .map_err(statement_failure)?;
    rows.into_iter()
        .map(|row| {
            Ok(BagItem {
                item: row.get(0),
                quantity: u16::try_from(row.get::<_, i32>(1))
                    .map_err(|_| StorageError::Incompatible)?,
            })
        })
        .collect()
}

pub(super) async fn burn_skin_item(
    tx: &Transaction<'_>,
    actor: i64,
    item: &str,
    operation: &str,
) -> Result<bool, StorageError> {
    let row = tx
        .query_opt(
            "SELECT s.slot_index, s.quantity
             FROM tbg_origins.inventory_slots s
             JOIN tbg_origins.item_definitions d ON d.item_id = s.item_id
             WHERE s.world_id = 1 AND s.character_id = $1 AND s.item_id = $2
               AND s.instance_id IS NULL AND s.quantity > s.reserved_qty AND d.stackable
             ORDER BY s.slot_index LIMIT 1 FOR UPDATE OF s",
            &[&actor, &item],
        )
        .await
        .map_err(statement_failure)?;
    let Some(row) = row else {
        return Ok(false);
    };
    let index: i16 = row.get(0);
    let amount: i32 = row.get(1);
    let statement = if amount == 1 {
        "DELETE FROM tbg_origins.inventory_slots
         WHERE world_id = 1 AND character_id = $1 AND slot_index = $2"
    } else {
        "UPDATE tbg_origins.inventory_slots SET quantity = quantity - 1
         WHERE world_id = 1 AND character_id = $1 AND slot_index = $2"
    };
    let changed = tx
        .execute(statement, &[&actor, &index])
        .await
        .map_err(statement_failure)?;
    if changed != 1 {
        return Err(StorageError::Conflict);
    }
    tx.execute(
        "INSERT INTO tbg_origins.item_transactions
             (operation_id, world_id, character_id, item_id, delta_qty, reason)
         VALUES ($1::text::uuid, 1, $2, $3, -1, 'mount_skin_unlock')",
        &[&operation, &actor, &item],
    )
    .await
    .map_err(statement_failure)?;
    Ok(true)
}
