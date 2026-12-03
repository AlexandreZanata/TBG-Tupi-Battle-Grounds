//! Move the canonical inventory instance without altering its durability or ownership.

use tokio_postgres::Transaction;

use super::{Slot, Status, StorageError, statement_failure};
use crate::persistence::uuid_text;

struct Item {
    id: String,
    definition: String,
}

pub(super) async fn equip(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    slot: Slot,
    instance: u128,
    definition: &str,
) -> Result<Status, StorageError> {
    let instance = uuid_text(instance);
    let row = tx
        .query_opt(
            "SELECT s.slot_index,d.bind_policy
         FROM tbg_origins.inventory_slots s
         JOIN tbg_origins.item_instances i ON i.instance_id=s.instance_id
           AND i.world_id=s.world_id AND i.owner_character_id=s.character_id AND i.item_id=s.item_id
         JOIN tbg_origins.item_definitions d ON d.item_id=s.item_id
         WHERE s.world_id=1 AND s.character_id=$1 AND s.instance_id=$2::text::uuid
           AND s.item_id=$3 AND s.quantity=1 AND s.reserved_qty=0
           AND i.location_kind='Inventory' AND d.category='MountGear' AND NOT d.stackable
         FOR UPDATE OF s,i",
            &[&actor, &instance, &definition],
        )
        .await
        .map_err(statement_failure)?;
    let Some(row) = row else {
        return Ok(Status::ItemUnavailable);
    };
    let freed: i16 = row.get(0);
    let bind = row.get::<_, &str>(1) == "BindOnEquip";
    let previous = equipped(tx, actor, mount, slot).await?;

    // This exact slot is freed by the incoming saddle, even with a full bag.
    changed(
        tx.execute(
            "DELETE FROM tbg_origins.inventory_slots
         WHERE world_id=1 AND character_id=$1 AND slot_index=$2 AND instance_id=$3::text::uuid",
            &[&actor, &freed, &instance],
        )
        .await
        .map_err(statement_failure)?,
    )?;

    if let Some(previous) = previous {
        return_to_bag(tx, actor, mount, slot, freed, previous).await?;
    }
    super::mutate::ensure_mount(tx, actor, mount).await?;
    let location = equipment_location(mount, slot);
    changed(tx.execute(
        "UPDATE tbg_origins.item_instances
         SET location_kind='Equipment',location_ref=$3,bound=bound OR $4,updated_at=transaction_timestamp()
         WHERE world_id=1 AND owner_character_id=$1 AND instance_id=$2::text::uuid
           AND location_kind='Inventory'",
        &[&actor, &instance, &location, &bind],
    ).await.map_err(statement_failure)?)?;
    tx.execute(
        "INSERT INTO tbg_origins.mount_equipment_slots
            (world_id,character_id,mount_content_id,slot,instance_id)
         VALUES(1,$1,$2,$3,$4::text::uuid)",
        &[&actor, &mount, &(slot as i16), &instance],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Status::Applied)
}

pub(super) async fn unequip(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    slot: Slot,
    capacity: i16,
) -> Result<Status, StorageError> {
    let Some(item) = equipped(tx, actor, mount, slot).await? else {
        return Ok(Status::ItemUnavailable);
    };
    let Some(free) = free_slots(tx, actor, capacity, 1).await?.into_iter().next() else {
        return Ok(Status::InventoryFull);
    };
    return_to_bag(tx, actor, mount, slot, free, item).await?;
    Ok(Status::Applied)
}

pub(super) async fn restore(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    capacity: i16,
    equipment: &[super::Equipped],
) -> Result<Status, StorageError> {
    let limit = i64::try_from(equipment.len()).map_err(|_| StorageError::Incompatible)?;
    let available = free_slots(tx, actor, capacity, limit).await?;
    if available.len() < equipment.len() {
        return Ok(Status::InventoryFull);
    }
    for (free, current) in available.into_iter().zip(equipment) {
        let item = equipped(tx, actor, mount, current.slot)
            .await?
            .ok_or(StorageError::Incompatible)?;
        return_to_bag(tx, actor, mount, current.slot, free, item).await?;
    }
    Ok(Status::Applied)
}

async fn free_slots(
    tx: &Transaction<'_>,
    actor: i64,
    capacity: i16,
    limit: i64,
) -> Result<Vec<i16>, StorageError> {
    tx.query(
        "SELECT candidate.slot::smallint
         FROM generate_series(0,$2::integer-1) AS candidate(slot)
         WHERE NOT EXISTS (
             SELECT FROM tbg_origins.inventory_slots s WHERE s.world_id=1 AND s.character_id=$1
               AND s.slot_index=candidate.slot
         ) ORDER BY candidate.slot LIMIT $3",
        &[&actor, &i32::from(capacity), &limit],
    )
    .await
    .map(|rows| rows.into_iter().map(|row| row.get(0)).collect())
    .map_err(statement_failure)
}

async fn equipped(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    slot: Slot,
) -> Result<Option<Item>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT i.instance_id::text,i.item_id,i.location_kind,i.location_ref
         FROM tbg_origins.mount_equipment_slots e
         JOIN tbg_origins.item_instances i ON i.instance_id=e.instance_id
         WHERE e.world_id=1 AND e.character_id=$1 AND e.mount_content_id=$2 AND e.slot=$3
         FOR UPDATE OF i",
            &[&actor, &mount, &(slot as i16)],
        )
        .await
        .map_err(statement_failure)?;
    let Some(row) = row else { return Ok(None) };
    if row.get::<_, &str>(2) != "Equipment"
        || row.get::<_, &str>(3) != equipment_location(mount, slot)
    {
        return Err(StorageError::Incompatible);
    }
    Ok(Some(Item {
        id: row.get(0),
        definition: row.get(1),
    }))
}

fn equipment_location(mount: &str, slot: Slot) -> String {
    format!("mount:{mount}:{}", slot as i16)
}

async fn return_to_bag(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    slot: Slot,
    free: i16,
    item: Item,
) -> Result<(), StorageError> {
    changed(
        tx.execute(
            "DELETE FROM tbg_origins.mount_equipment_slots
         WHERE world_id=1 AND character_id=$1 AND mount_content_id=$2 AND slot=$3
           AND instance_id=$4::text::uuid",
            &[&actor, &mount, &(slot as i16), &item.id],
        )
        .await
        .map_err(statement_failure)?,
    )?;
    changed(
        tx.execute(
            "UPDATE tbg_origins.item_instances
         SET location_kind='Inventory',location_ref=$3,updated_at=transaction_timestamp()
         WHERE world_id=1 AND owner_character_id=$1 AND instance_id=$2::text::uuid
           AND location_kind='Equipment'",
            &[&actor, &item.id, &format!("char:{actor}:slot:{free}")],
        )
        .await
        .map_err(statement_failure)?,
    )?;
    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots (world_id,character_id,slot_index,item_id,quantity,instance_id)
         VALUES(1,$1,$2,$3,1,$4::text::uuid)",
        &[&actor, &free, &item.definition, &item.id],
    ).await.map_err(statement_failure)?;
    Ok(())
}

pub(super) async fn burn_skin_item(
    tx: &Transaction<'_>,
    actor: i64,
    item: &str,
    operation: &str,
) -> Result<bool, StorageError> {
    let row = tx
        .query_opt(
            "SELECT s.slot_index,s.quantity
         FROM tbg_origins.inventory_slots s
         JOIN tbg_origins.item_definitions d ON d.item_id=s.item_id
         WHERE s.world_id=1 AND s.character_id=$1 AND s.item_id=$2
           AND s.instance_id IS NULL AND s.quantity>s.reserved_qty AND d.stackable
         ORDER BY s.slot_index LIMIT 1 FOR UPDATE OF s",
            &[&actor, &item],
        )
        .await
        .map_err(statement_failure)?;
    let Some(row) = row else { return Ok(false) };
    let index: i16 = row.get(0);
    let amount: i32 = row.get(1);
    let statement = if amount == 1 {
        "DELETE FROM tbg_origins.inventory_slots WHERE world_id=1 AND character_id=$1 AND slot_index=$2"
    } else {
        "UPDATE tbg_origins.inventory_slots SET quantity=quantity-1
         WHERE world_id=1 AND character_id=$1 AND slot_index=$2"
    };
    changed(
        tx.execute(statement, &[&actor, &index])
            .await
            .map_err(statement_failure)?,
    )?;
    tx.execute(
        "INSERT INTO tbg_origins.item_transactions
             (operation_id,world_id,character_id,item_id,delta_qty,reason)
         VALUES($1::text::uuid,1,$2,$3,-1,'mount_skin_unlock')",
        &[&operation, &actor, &item],
    )
    .await
    .map_err(statement_failure)?;
    Ok(true)
}

fn changed(rows: u64) -> Result<(), StorageError> {
    if rows == 1 {
        Ok(())
    } else {
        Err(StorageError::Conflict)
    }
}
