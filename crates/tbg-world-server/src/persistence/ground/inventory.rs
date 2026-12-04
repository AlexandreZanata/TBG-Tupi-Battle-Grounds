//! Capacity, stack filling and instance minting in the existing character inventory.
use super::{GroundDrop, Hunting, InventoryView, StorageError, statement_failure};
use std::collections::{BTreeMap, BTreeSet};
use tbg_world_protocol::InventoryStack;
use tokio_postgres::Transaction;

pub(super) async fn views(
    tx: &Transaction<'_>,
    ids: &[i64],
    default: u16,
) -> Result<BTreeMap<i64, InventoryView>, StorageError> {
    let mut views: BTreeMap<_, _> = ids
        .iter()
        .map(|id| {
            (
                *id,
                InventoryView {
                    capacity: default,
                    carried_count: 2,
                    carried_weapons: 3,
                    carriage_revision: 1,
                    ..Default::default()
                },
            )
        })
        .collect();
    let rows = tx
        .query(
            "SELECT p.character_id,p.inventory_capacity,COALESCE(v.carried | v.physical,3),COALESCE(v.revision,1),COALESCE(bit_count(v.carried::bit(16))+v.physical_count::bigint,2)
             FROM tbg_origins.character_progression p LEFT JOIN tbg_origins.outpost_vaults v USING(world_id,character_id)
             WHERE world_id=1
             AND character_id=ANY($1)",
            &[&ids],
        )
        .await
        .map_err(statement_failure)?;
    for r in rows {
        if let Some(v) = views.get_mut(&r.get::<_, i64>(0)) {
            v.capacity = r.get::<_, i16>(1) as u16;
            v.carried_weapons = r.get::<_, i32>(2) as u16;
            v.carriage_revision = r.get::<_, i64>(3) as u64;
            v.carried_count = r.get::<_, i64>(4) as u8;
        }
    }
    let rows = tx
        .query(
            "SELECT character_id,item_id,quantity
             FROM tbg_origins.inventory_slots
             WHERE world_id=1
             AND character_id=ANY($1)
             ORDER BY character_id,slot_index",
            &[&ids],
        )
        .await
        .map_err(statement_failure)?;
    for r in rows {
        if let Some(v) = views.get_mut(&r.get::<_, i64>(0)) {
            v.stacks.push(InventoryStack {
                item_id: r.get(1),
                quantity: u16::try_from(r.get::<_, i32>(2))
                    .map_err(|_| StorageError::Incompatible)?,
            });
            v.used_slots += 1;
        }
    }
    Ok(views)
}

pub(super) async fn claim(
    tx: &Transaction<'_>,
    h: &Hunting,
    who: i64,
    d: &GroundDrop,
) -> Result<bool, StorageError> {
    let id = d.id as i64;
    let item = h
        .catalog
        .items
        .get(&d.item_id)
        .ok_or(StorageError::Incompatible)?;
    // This row is the serialisation point for slot allocation across drops and concurrent workers.
    let capacity = super::goods::lock(tx, who).await?;
    if item.category == tbg_world_backend::content::ItemCategory::Weapon {
        let row=tx.query_opt("SELECT bit_count(carried::bit(16)) + physical_count::bigint FROM tbg_origins.outpost_vaults WHERE world_id=1 AND character_id=$1 FOR UPDATE",&[&who]).await.map_err(statement_failure)?;
        if row.map_or(2, |r| r.get::<_, i64>(0)) + i64::from(d.quantity) > 2 {
            return Ok(false);
        }
    }
    let mut stacks = Vec::new();
    let mut occupied = BTreeSet::new();
    let mut left = i32::from(d.quantity);
    let rows = tx
        .query(
            "SELECT slot_index,item_id,quantity
             FROM tbg_origins.inventory_slots
             WHERE world_id=1
             AND character_id=$1
             ORDER BY slot_index
             FOR UPDATE",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    for row in rows {
        let index: i16 = row.get(0);
        occupied.insert(index);
        if item.stackable && row.get::<_, &str>(1) == d.item_id {
            let add = left.min((item.max_stack as i32 - row.get::<_, i32>(2)).max(0));
            if add > 0 {
                stacks.push((index, add, false));
                left -= add;
            }
        }
    }
    for index in (0..capacity).filter(|i| !occupied.contains(i)) {
        if left == 0 {
            break;
        }
        let add = left.min(item.max_stack as i32);
        stacks.push((index, add, true));
        left -= add;
    }
    if left > 0 {
        return Ok(false);
    }
    let claimed = tx
        .execute(
            "UPDATE tbg_origins.ground_drops
             SET claimant=$2,claimed_at=clock_timestamp()
             WHERE id=$1
             AND claimant IS NULL
             AND expires_at>clock_timestamp()",
            &[&id, &who],
        )
        .await
        .map_err(statement_failure)?;
    if claimed != 1 {
        return Ok(false);
    }
    for (index, add, new) in stacks {
        if !new {
            tx.execute(
                "UPDATE tbg_origins.inventory_slots
             SET quantity=quantity+$3
             WHERE world_id=1
             AND character_id=$1
             AND slot_index=$2",
                &[&who, &index, &add],
            )
            .await
            .map_err(statement_failure)?;
            continue;
        }
        let instance = if item.stackable {
            None
        } else {
            let key:String=tx.query_one("INSERT INTO tbg_origins.item_instances(instance_id,world_id,item_id,owner_character_id,location_kind,location_ref,durability,max_durability,bound,origin)
             VALUES(gen_random_uuid(),1,$1,$2,'Inventory',$5,$3,$3,$4,'loot')
             RETURNING instance_id::text",&[&d.item_id,&who,&(item.max_durability as i32),&matches!(item.bind_policy,tbg_world_backend::content::BindPolicy::BindOnPickup),&format!("char:{who}:slot:{index}")]).await.map_err(statement_failure)?.get(0);
            Some(key)
        };
        tx.execute("INSERT INTO tbg_origins.inventory_slots(world_id,character_id,slot_index,item_id,quantity,instance_id)
             VALUES(1,$1,$2,$3,$4,$5::text::uuid)",&[&who,&index,&d.item_id,&add,&instance]).await.map_err(statement_failure)?;
    }
    tx.execute("INSERT INTO tbg_origins.item_transactions(operation_id,world_id,character_id,item_id,delta_qty,reason)
             VALUES(md5('tbg-ground-v1/'||$1::bigint::text)::uuid,1,$2,$3,$4,'ground_pickup')",&[&id,&who,&d.item_id,&i32::from(d.quantity)]).await.map_err(statement_failure)?;
    Ok(true)
}
