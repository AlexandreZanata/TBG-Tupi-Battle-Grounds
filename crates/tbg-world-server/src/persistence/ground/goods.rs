//! Merchant goods occupy the same economy slots as items collected in the field: farmers,
//! the Resource Market and ground loot all change one canonical inventory.
use super::{StorageError, statement_failure};
use tokio_postgres::Transaction;
const GOODS: [&str; 3] = ["plant_fiber", "wood", "healing_herb"];

pub(crate) async fn lock(tx: &Transaction<'_>, who: i64) -> Result<i16, StorageError> {
    tx.execute("INSERT INTO tbg_origins.character_progression(world_id,character_id,active_mount_id,respawn_region_content_id)
             SELECT 1,$1,c.mount_content_id,r.region_content_id
             FROM tbg_origins.characters c
             JOIN tbg_origins.character_locations l USING(world_id,character_id)
             JOIN tbg_origins.regions r USING(world_id,region_id)
             WHERE c.world_id=1
             AND c.character_id=$1
             ON CONFLICT DO NOTHING",&[&who]).await.map_err(statement_failure)?;
    Ok(tx
        .query_one(
            "SELECT inventory_capacity
             FROM tbg_origins.character_progression
             WHERE world_id=1
             AND character_id=$1
             FOR UPDATE",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}
pub(crate) async fn amounts(tx: &Transaction<'_>, who: i64) -> Result<[u16; 3], StorageError> {
    let mut amounts = [0; 3];
    let rows = tx
        .query(
            "SELECT item_id,sum(quantity-reserved_qty)
             FROM tbg_origins.inventory_slots
             WHERE world_id=1
             AND character_id=$1
             AND item_id=ANY($2)
             GROUP BY item_id",
            &[&who, &&GOODS[..]],
        )
        .await
        .map_err(statement_failure)?;
    for r in rows {
        if let Some(i) = GOODS.iter().position(|&id| id == r.get::<_, &str>(0)) {
            amounts[i] = r.get::<_, i64>(1).clamp(0, 999) as u16;
        }
    }
    Ok(amounts)
}
struct Slot {
    item: String,
    original: i32,
    quantity: i32,
    reserved: i32,
}
pub(crate) async fn adjust(
    tx: &Transaction<'_>,
    who: i64,
    delta: [i32; 3],
) -> Result<bool, StorageError> {
    let changes: Vec<(&str, i32)> = GOODS.iter().copied().zip(delta).collect();
    apply(tx, who, &changes).await
}

/// Unreserved units of each item in the bag, for the given items.
pub(crate) async fn owned(
    tx: &Transaction<'_>,
    who: i64,
    items: &[&str],
) -> Result<Vec<i64>, StorageError> {
    let rows = tx
        .query(
            "SELECT item_id,sum(quantity-reserved_qty)::bigint
             FROM tbg_origins.inventory_slots
             WHERE world_id=1 AND character_id=$1 AND item_id=ANY($2)
             GROUP BY item_id",
            &[&who, &items],
        )
        .await
        .map_err(statement_failure)?;
    Ok(items
        .iter()
        .map(|id| {
            rows.iter()
                .find(|r| r.get::<_, &str>(0) == *id)
                .map_or(0, |r| r.get::<_, i64>(1).max(0))
        })
        .collect())
}

/// Take and add stackable quantities in the bag: removals use unreserved units only, additions
/// fill existing stacks before free slots. `false` (with nothing written) when either cannot
/// be done in full. Locks the progression row, then every bag slot of the character.
pub(crate) async fn apply(
    tx: &Transaction<'_>,
    who: i64,
    changes: &[(&str, i32)],
) -> Result<bool, StorageError> {
    let capacity = lock(tx, who).await?;
    let mut slots: Vec<Option<Slot>> = (0..capacity).map(|_| None).collect();
    let rows = tx
        .query(
            "SELECT slot_index,item_id,quantity,reserved_qty
             FROM tbg_origins.inventory_slots
             WHERE world_id=1
             AND character_id=$1
             ORDER BY slot_index
             FOR UPDATE",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    for r in rows {
        let i = r.get::<_, i16>(0) as usize;
        let q = r.get(2);
        *slots.get_mut(i).ok_or(StorageError::Incompatible)? = Some(Slot {
            item: r.get(1),
            original: q,
            quantity: q,
            reserved: r.get(3),
        });
    }
    for (item, delta) in changes.iter().filter(|(_, d)| *d < 0) {
        let mut need = -*delta;
        for s in slots.iter_mut().flatten().filter(|s| s.item == *item) {
            let take = need.min(s.quantity - s.reserved);
            s.quantity -= take;
            need -= take;
        }
        if need != 0 {
            return Ok(false);
        }
    }
    for (item, delta) in changes.iter().filter(|(_, d)| *d > 0) {
        if !fill(tx, &mut slots, item, *delta).await? {
            return Ok(false);
        }
    }
    store(tx, who, slots).await?;
    Ok(true)
}

async fn fill(
    tx: &Transaction<'_>,
    slots: &mut [Option<Slot>],
    item: &str,
    mut left: i32,
) -> Result<bool, StorageError> {
    let max: i32 = tx
        .query_one(
            "SELECT max_stack FROM tbg_origins.item_definitions WHERE item_id=$1",
            &[&item],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    for s in slots.iter_mut().flatten().filter(|s| s.item == item) {
        let add = left.min(max - s.quantity).max(0);
        s.quantity += add;
        left -= add;
    }
    for s in slots.iter_mut() {
        if left == 0 {
            break;
        }
        if s.as_ref().is_none_or(|s| s.quantity == 0) {
            let amount = left.min(max);
            *s = Some(Slot {
                item: item.into(),
                quantity: amount,
                // A refilled slot may hold another item now: always write it.
                original: -1,
                reserved: 0,
            });
            left -= amount;
        }
    }
    Ok(left == 0)
}

async fn store(
    tx: &Transaction<'_>,
    who: i64,
    slots: Vec<Option<Slot>>,
) -> Result<(), StorageError> {
    for (i, s) in slots
        .into_iter()
        .enumerate()
        .filter_map(|(i, s)| s.map(|s| (i, s)))
    {
        let i = i as i16;
        if s.quantity == s.original {
            continue;
        }
        if s.quantity == 0 {
            tx.execute("DELETE FROM tbg_origins.inventory_slots WHERE world_id=1 AND character_id=$1 AND slot_index=$2",&[&who,&i]).await.map_err(statement_failure)?;
        } else {
            tx.execute("INSERT INTO tbg_origins.inventory_slots(world_id,character_id,slot_index,item_id,quantity)
             VALUES(1,$1,$2,$3,$4)
             ON CONFLICT(world_id,character_id,slot_index) DO UPDATE
             SET item_id=excluded.item_id,quantity=excluded.quantity",&[&who,&i,&s.item,&s.quantity]).await.map_err(statement_failure)?;
        }
    }
    Ok(())
}
