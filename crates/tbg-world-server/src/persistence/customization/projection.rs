//! Read compact public mount states and the requesting character's private options.

use std::collections::BTreeMap;

use tokio_postgres::{Client, GenericClient, Transaction, error::SqlState};

use super::{BagItem, Equipped, MountState, Slot, StorageError, statement_failure};

const SELECT_STATE: &str = "SELECT m.mount_content_id,m.revision,m.skin_id,m.saddle_skin_id,
            e.slot,e.instance_id::text,i.item_id
     FROM tbg_origins.mount_customizations m
     LEFT JOIN tbg_origins.mount_equipment_slots e
         USING(world_id,character_id,mount_content_id)
     LEFT JOIN tbg_origins.item_instances i ON i.instance_id=e.instance_id
     WHERE m.world_id=1 AND m.character_id=$1 AND ($2::text IS NULL OR m.mount_content_id=$2)
     ORDER BY m.mount_content_id,e.slot LIMIT 108";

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
    mount: &str,
) -> Result<Option<MountState>, StorageError> {
    states(tx, actor, Some(mount))
        .await
        .map(|states| states.into_iter().next())
        .map_err(|error| match error {
            QueryError::BeforeMigration => StorageError::Unavailable,
            QueryError::Failed(error) => error,
        })
}

enum QueryError {
    BeforeMigration,
    Failed(StorageError),
}

async fn states(
    client: &impl GenericClient,
    actor: i64,
    mount: Option<&str>,
) -> Result<Vec<MountState>, QueryError> {
    let rows = client
        .query(SELECT_STATE, &[&actor, &mount])
        .await
        .map_err(|error| {
            if error.code() == Some(&SqlState::UNDEFINED_TABLE) {
                QueryError::BeforeMigration
            } else {
                QueryError::Failed(statement_failure(error))
            }
        })?;
    let mut result = BTreeMap::new();
    for row in rows {
        let key: String = row.get(0);
        let revision: i64 = row.get(1);
        let state = result.entry(key.clone()).or_insert_with(|| MountState {
            mount: key,
            revision: revision as u64,
            skin: row.get(2),
            saddle_skin: row.get(3),
            equipment: Vec::new(),
        });
        if let Some(slot) = row.get::<_, Option<i16>>(4) {
            state.equipment.push(Equipped {
                slot: Slot::stored(slot).map_err(QueryError::Failed)?,
                instance: row
                    .get::<_, Option<String>>(5)
                    .ok_or(QueryError::Failed(StorageError::Incompatible))?,
                item: row
                    .get::<_, Option<String>>(6)
                    .ok_or(QueryError::Failed(StorageError::Incompatible))?,
            });
        }
    }
    Ok(result.into_values().collect())
}

pub(super) async fn collection(
    tx: &Transaction<'_>,
    actor: i64,
) -> Result<Vec<String>, StorageError> {
    let rows = tx
        .query(
            "SELECT skin_id FROM tbg_origins.mount_unlocked_skins
         WHERE world_id=1 AND character_id=$1 ORDER BY skin_id LIMIT 512",
            &[&actor],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows.into_iter().map(|row| row.get(0)).collect())
}

pub(super) async fn bag(tx: &Transaction<'_>, actor: i64) -> Result<Vec<BagItem>, StorageError> {
    let rows = tx
        .query(
            "SELECT item_id,instance_id::text,quantity-reserved_qty
         FROM tbg_origins.inventory_slots WHERE world_id=1 AND character_id=$1
           AND quantity>reserved_qty ORDER BY slot_index LIMIT 60",
            &[&actor],
        )
        .await
        .map_err(statement_failure)?;
    rows.into_iter()
        .map(|row| {
            Ok(BagItem {
                item: row.get(0),
                instance: row.get(1),
                quantity: u16::try_from(row.get::<_, i32>(2))
                    .map_err(|_| StorageError::Incompatible)?,
            })
        })
        .collect()
}
