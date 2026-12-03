//! Reserve inventory capacity, plan all removals and grants, then persist the complete result.

use serde::{Deserialize, Serialize};
use tbg_world_backend::content::{BackendCatalog, BindPolicy, ItemQty};
use tbg_world_backend::ids::Uuid128;
use tokio_postgres::Transaction;

use super::super::{StorageError, ground, statement_failure};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Instance {
    Stack,
    Existing(String),
    New { durability: i32, bound: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Slot {
    item: String,
    quantity: i32,
    reserved: i32,
    instance: Instance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Grant {
    pub item: String,
    pub quantity: i32,
    stack_size: i32,
    durability: i32,
    bound: bool,
    stackable: bool,
}

impl Grant {
    pub fn new(
        catalog: &BackendCatalog,
        item: &ItemQty,
        multiplier: u16,
    ) -> Result<Self, StorageError> {
        let def = catalog
            .items
            .get(&item.item_id)
            .ok_or(StorageError::Incompatible)?;
        let quantity = item
            .qty
            .checked_mul(u32::from(multiplier))
            .and_then(|value| i32::try_from(value).ok())
            .ok_or(StorageError::RejectedOperation)?;
        let stack_size = u16::try_from(def.max_stack).map_err(|_| StorageError::Incompatible)?;
        Ok(Self {
            item: item.item_id.clone(),
            quantity,
            stack_size: i32::from(stack_size),
            durability: i32::try_from(def.max_durability)
                .map_err(|_| StorageError::Incompatible)?,
            bound: def.bind_policy == BindPolicy::BindOnPickup,
            stackable: def.stackable,
        })
    }
}

pub(super) struct Inventory {
    before: Vec<Option<Slot>>,
    after: Vec<Option<Slot>>,
}

impl Inventory {
    pub async fn load(tx: &Transaction<'_>, character: i64) -> Result<Self, StorageError> {
        let capacity = ground::goods::lock(tx, character).await?;
        let mut before =
            vec![None; usize::try_from(capacity).map_err(|_| StorageError::Incompatible)?];
        let rows = tx
            .query(
                "SELECT slot_index, item_id, quantity, reserved_qty, instance_id::text
                 FROM tbg_origins.inventory_slots WHERE world_id=1 AND character_id=$1
                 ORDER BY slot_index FOR UPDATE",
                &[&character],
            )
            .await
            .map_err(statement_failure)?;
        for row in rows {
            let index: i16 = row.get(0);
            let slot = before
                .get_mut(usize::try_from(index).map_err(|_| StorageError::Incompatible)?)
                .ok_or(StorageError::Incompatible)?;
            *slot = Some(Slot {
                item: row.get(1),
                quantity: row.get(2),
                reserved: row.get(3),
                instance: row
                    .get::<_, Option<String>>(4)
                    .map_or(Instance::Stack, Instance::Existing),
            });
        }
        let after = before.clone();
        Ok(Self { before, after })
    }

    pub fn owned(&self, item: &str) -> u32 {
        self.after
            .iter()
            .flatten()
            .filter(|slot| slot.item == item)
            .map(|slot| (slot.quantity - slot.reserved) as u32)
            .fold(0, u32::saturating_add)
    }

    pub fn take(&mut self, item: &ItemQty, multiplier: u16) -> bool {
        let Some(mut left) = item
            .qty
            .checked_mul(u32::from(multiplier))
            .and_then(|x| i32::try_from(x).ok())
        else {
            return false;
        };
        for current in &mut self.after {
            let Some(slot) = current
                .as_mut()
                .filter(|slot| slot.item == item.item_id && slot.instance == Instance::Stack)
            else {
                continue;
            };
            let take = left.min(slot.quantity - slot.reserved);
            slot.quantity -= take;
            left -= take;
            if slot.quantity == 0 {
                *current = None;
            }
            if left == 0 {
                return true;
            }
        }
        false
    }

    pub fn grant(&mut self, grant: &Grant) -> bool {
        let mut left = grant.quantity;
        for slot in self.after.iter_mut().flatten().filter(|slot| {
            grant.stackable && slot.item == grant.item && slot.instance == Instance::Stack
        }) {
            let add = left.min((grant.stack_size - slot.quantity).max(0));
            slot.quantity += add;
            left -= add;
        }
        for current in self.after.iter_mut().filter(|slot| slot.is_none()) {
            if left == 0 {
                break;
            }
            let quantity = left.min(grant.stack_size);
            let instance = if grant.stackable {
                Instance::Stack
            } else {
                Instance::New {
                    durability: grant.durability,
                    bound: grant.bound,
                }
            };
            *current = Some(Slot {
                item: grant.item.clone(),
                quantity,
                reserved: 0,
                instance,
            });
            left -= quantity;
        }
        left == 0
    }

    pub fn upgrade_target(&self, item: &str) -> Option<&str> {
        self.after
            .iter()
            .flatten()
            .find_map(|slot| match &slot.instance {
                Instance::Existing(id) if slot.item == item && slot.reserved == 0 => {
                    Some(id.as_str())
                }
                _ => None,
            })
    }

    pub async fn persist(
        &self,
        tx: &Transaction<'_>,
        character: i64,
        operation: Uuid128,
        reason: &str,
    ) -> Result<(), StorageError> {
        let operation = operation.to_hyphenated();
        for (index, (old, new)) in self.before.iter().zip(&self.after).enumerate() {
            if old == new {
                continue;
            }
            let index = i16::try_from(index).map_err(|_| StorageError::Incompatible)?;
            persist_slot(tx, character, index, new.as_ref()).await?;
            log_slot_change(
                tx,
                character,
                old.as_ref(),
                new.as_ref(),
                &operation,
                reason,
            )
            .await?;
        }
        Ok(())
    }
}

async fn persist_slot(
    tx: &Transaction<'_>,
    character: i64,
    index: i16,
    new: Option<&Slot>,
) -> Result<(), StorageError> {
    let Some(slot) = new else {
        tx.execute(
            "DELETE FROM tbg_origins.inventory_slots
             WHERE world_id=1 AND character_id=$1 AND slot_index=$2",
            &[&character, &index],
        )
        .await
        .map_err(statement_failure)?;
        return Ok(());
    };
    let instance: Option<String> = match &slot.instance {
        Instance::Stack => None,
        Instance::Existing(id) => Some(id.clone()),
        Instance::New { durability, bound } => Some(tx.query_one(
            "INSERT INTO tbg_origins.item_instances
                 (instance_id,world_id,item_id,owner_character_id,location_kind,location_ref,durability,max_durability,bound)
             VALUES(gen_random_uuid(),1,$1,$2,'Inventory',$3,$4,$4,$5)
             RETURNING instance_id::text",
            &[&slot.item, &character, &format!("char:{character}:slot:{index}"), durability, bound],
        )
        .await
        .map_err(statement_failure)?
        .get(0)),
    };
    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots
             (world_id,character_id,slot_index,item_id,quantity,reserved_qty,instance_id)
         VALUES(1,$1,$2,$3,$4,$5,$6::text::uuid)
         ON CONFLICT(world_id,character_id,slot_index) DO UPDATE SET
            item_id=excluded.item_id, quantity=excluded.quantity,
            reserved_qty=excluded.reserved_qty, instance_id=excluded.instance_id",
        &[
            &character,
            &index,
            &slot.item,
            &slot.quantity,
            &slot.reserved,
            &instance,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn log_slot_change(
    tx: &Transaction<'_>,
    character: i64,
    old: Option<&Slot>,
    new: Option<&Slot>,
    operation: &str,
    reason: &str,
) -> Result<(), StorageError> {
    let prior_matching = |slot: &Slot| {
        old.filter(|prior| prior.item == slot.item)
            .map_or(0, |prior| prior.quantity)
    };
    let after_matching = |slot: &Slot| {
        new.filter(|after| after.item == slot.item)
            .map_or(0, |after| after.quantity)
    };
    if let Some(slot) = old {
        let delta = after_matching(slot) - slot.quantity;
        if delta < 0 {
            log_item(tx, character, &slot.item, delta, operation, reason).await?;
        }
    }
    if let Some(slot) = new {
        let delta = slot.quantity - prior_matching(slot);
        if delta > 0 {
            log_item(tx, character, &slot.item, delta, operation, reason).await?;
        }
    }
    Ok(())
}

async fn log_item(
    tx: &Transaction<'_>,
    character: i64,
    item: &str,
    delta: i32,
    operation: &str,
    reason: &str,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.item_transactions
             (operation_id,world_id,character_id,item_id,delta_qty,reason)
         VALUES ($1::text::uuid,1,$2,$3,$4,$5)",
        &[&operation, &character, &item, &delta, &reason],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}
