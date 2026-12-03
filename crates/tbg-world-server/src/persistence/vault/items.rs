//! Move an entire, unreserved slot while retaining the instance, owner, quality and durability.
use super::{StorageError, statement_failure};
use tbg_world_protocol::VaultSlot;
use tokio_postgres::Transaction;

#[derive(Clone, Copy)]
pub(super) enum Place {
    Bag,
    Storage,
    Overflow,
}
impl Place {
    fn table(self) -> &'static str {
        match self {
            Self::Bag => "tbg_origins.inventory_slots",
            Self::Storage => "tbg_origins.storage_slots",
            Self::Overflow => "tbg_origins.outpost_vault_overflow",
        }
    }
    fn location(self) -> &'static str {
        match self {
            Self::Bag => "Inventory",
            Self::Storage | Self::Overflow => "Storage",
        }
    }
    fn reservations(self) -> &'static str {
        match self {
            Self::Bag => "reserved_qty",
            Self::Storage | Self::Overflow => "0",
        }
    }
}

pub(super) struct Occupant {
    pub view: VaultSlot,
    pub instance: Option<String>,
    pub reserved: i32,
    pub weapon: bool,
    pub ordinal: Option<i16>,
}
pub(super) async fn read(
    tx: &Transaction<'_>,
    who: i64,
    place: Place,
) -> Result<Vec<Occupant>, StorageError> {
    // Table and column expressions come exclusively from Place.
    let sql=format!("SELECT s.slot_index,s.item_id,s.quantity,s.instance_id::text,{},d.category='Weapon',o.ordinal FROM {} s
                     JOIN tbg_origins.item_definitions d USING(item_id) LEFT JOIN tbg_origins.outpost_weapon_ordinals o USING(item_id)
                     WHERE s.world_id=1 AND s.character_id=$1 ORDER BY s.slot_index FOR UPDATE OF s",place.reservations(),place.table());
    tx.query(&sql, &[&who])
        .await
        .map_err(statement_failure)?
        .into_iter()
        .map(|row| {
            let slot =
                u16::try_from(row.get::<_, i16>(0)).map_err(|_| StorageError::Incompatible)?;
            let quantity =
                u16::try_from(row.get::<_, i32>(2)).map_err(|_| StorageError::Incompatible)?;
            Ok(Occupant {
                view: VaultSlot {
                    slot,
                    item_id: row.get(1),
                    quantity,
                },
                instance: row.get(3),
                reserved: row.get(4),
                weapon: row.get(5),
                ordinal: row.get(6),
            })
        })
        .collect()
}

pub(super) async fn move_slot(
    tx: &Transaction<'_>,
    who: i64,
    slot: u16,
    source: &[Occupant],
    destination: &[Occupant],
    capacity: i16,
    deposit: bool,
) -> Result<bool, StorageError> {
    let Some(item) = source
        .iter()
        .find(|row| row.view.slot == slot && row.reserved == 0)
    else {
        return Ok(false);
    };
    let Some(free) =
        (0..capacity).find(|i| destination.iter().all(|row| row.view.slot != *i as u16))
    else {
        return Ok(false);
    };
    let (from, to) = if deposit {
        (Place::Bag, Place::Storage)
    } else if slot >= 120 {
        (Place::Overflow, Place::Bag)
    } else {
        (Place::Storage, Place::Bag)
    };
    let deleted = tx
        .execute(
            &format!(
                "DELETE FROM {} WHERE world_id=1 AND character_id=$1 AND slot_index=$2",
                from.table()
            ),
            &[&who, &(slot as i16)],
        )
        .await
        .map_err(statement_failure)?;
    if deleted != 1 {
        return Err(StorageError::Conflict);
    }
    if let Some(key) = &item.instance {
        let moved=tx.execute("UPDATE tbg_origins.item_instances SET location_kind=$4,location_ref=$5,updated_at=clock_timestamp()
                  WHERE world_id=1 AND owner_character_id=$1 AND instance_id=$2::text::uuid AND location_kind=$3",
                  &[&who,key,&from.location(),&to.location(),&format!("char:{who}:slot:{free}")]).await.map_err(statement_failure)?;
        if moved != 1 {
            return Err(StorageError::Conflict);
        }
    }
    tx.execute(
        &format!(
            "INSERT INTO {} (world_id,character_id,slot_index,item_id,quantity,instance_id)
                      VALUES (1,$1,$2,$3,$4,$5::text::uuid)",
            to.table()
        ),
        &[
            &who,
            &free,
            &item.view.item_id,
            &i32::from(item.view.quantity),
            &item.instance,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(true)
}
