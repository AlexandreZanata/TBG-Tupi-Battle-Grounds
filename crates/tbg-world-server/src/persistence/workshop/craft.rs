//! Settle one craft inside the caller's savepoint. Lock order, shared with commerce, the bank
//! and loot: the character's progression and bag rows, then its wallet (only when the recipe
//! costs coins), then the receipt and the outbox event, published only after commit. A weapon
//! recipe mints one individual instance into the bag, or the vault when the belt is full; a
//! saddle or armor recipe mints one into a free bag slot (ECO05), and so does a wear recipe
//! (ADR-0056).
use super::{Request, armory, goods, plan::Plan};
use crate::persistence::{StorageError, statement_failure, uuid_text};
use sha2::{Digest, Sha256};
use tbg_world_backend::{
    content::{CraftingStationDef, FeeSink},
    error::BackendError,
    ids::Uuid128,
    pg_store::monetary::{self, Coins},
};
use tbg_world_protocol::CraftResult;
use tokio_postgres::Transaction;

/// The identity of a craft: the character's crafting revision, stable across retries.
pub(super) fn operation_id(who: i64, revision: i64) -> Result<Uuid128, StorageError> {
    let digest = Sha256::digest(format!("TBG-WORKSHOP-CRAFT:{who}:{revision}"));
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x50;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    Uuid128::parse_hyphenated(&uuid_text(u128::from_be_bytes(raw)))
        .map_err(|_| StorageError::Incompatible)
}

/// Charge a recipe's cost through the monetary core: a system fee or burned coins. A future
/// player-owned workshop would receive a transfer instead, never a burn.
pub(super) async fn charge(
    tx: &Transaction<'_>,
    who: i64,
    station: &CraftingStationDef,
    (cost, memo): (i64, &str),
    operation: Uuid128,
) -> Result<Result<Option<(String, &'static str)>, CraftResult>, StorageError> {
    if cost == 0 {
        return Ok(Ok(None));
    }
    let op = monetary::Operation {
        id: operation,
        kind: "workshop_craft",
        world: 1,
    };
    let coins = Coins::new(cost).map_err(|_| StorageError::Incompatible)?;
    let (charged, sink) = match station.fee_sink {
        FeeSink::SystemFee => (monetary::fee(tx, op, who, coins, memo).await, "system_fee"),
        FeeSink::Burn => (monetary::burn(tx, op, who, coins, memo).await, "burn"),
    };
    match charged {
        Ok(monetary::Outcome::Applied { .. }) => {}
        Err(BackendError::InsufficientFunds { .. }) => {
            return Ok(Err(CraftResult::InsufficientFunds));
        }
        // The revision is fresh under the character lock; a ledger replay means corruption.
        _ => return Err(StorageError::Conflict),
    }
    let tx_id = monetary::transaction_id(tx, &op)
        .await
        .map_err(|_| StorageError::Conflict)?
        .ok_or(StorageError::Conflict)?;
    Ok(Ok(Some((tx_id, sink))))
}

/// What one workshop operation changed, as its receipt records it.
pub(super) struct Entry<'a> {
    pub recipe: &'a tbg_world_backend::content::CraftingRecipeDef,
    pub index: u8,
    pub batch: i32,
    /// The player's side: inputs consumed (-) and outputs received (+).
    pub goods: &'a [(&'a str, i32)],
    pub cost: i64,
    /// `craft`, `upgrade` or `repair`.
    pub operation: &'static str,
    /// The item made or serviced (a family service names no output of its own).
    pub output: &'a str,
    /// ECO04: the weapon made or serviced and its upgrade level and durability afterwards.
    pub weapon: Option<(String, i16, i32)>,
}

pub(super) async fn record(
    tx: &Transaction<'_>,
    req: &Request,
    station: &CraftingStationDef,
    entry: &Entry<'_>,
    (revision, operation): (i64, Uuid128),
    charged: Option<(String, &str)>,
) -> Result<(), StorageError> {
    let who = req.character;
    let items: Vec<&str> = entry.goods.iter().map(|(id, _)| *id).collect();
    let deltas: Vec<i32> = entry.goods.iter().map(|(_, d)| *d).collect();
    let made = entry
        .goods
        .iter()
        .find(|(_, d)| *d > 0)
        .map_or(1, |(_, d)| *d);
    let catalog = i32::try_from(req.catalog).map_err(|_| StorageError::Incompatible)?;
    let (tx_id, sink) = charged.map_or((None, None), |(id, sink)| (Some(id), Some(sink)));
    let (instance, level, durability) = entry
        .weapon
        .clone()
        .map_or((None, None, None), |(i, l, d)| (Some(i), Some(l), Some(d)));
    let op = operation.to_hyphenated();
    tx.execute(
        "INSERT INTO tbg_origins.crafting_receipts (receipt_id, operation_id, world_id,
             character_id, recipe_id, output_item_id, output_qty, fee_paid, revision, station_id,
             recipe_index, batch, catalog_revision, items, item_deltas, cost_sink, tx_id,
             operation, instance_id, upgrade_level, durability)
         VALUES (gen_random_uuid(), $1::text::uuid, 1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11,
             $12, $13, $14, $15::text::uuid, $16, $17::text::uuid, $18, $19)",
        &[
            &op,
            &who,
            &entry.recipe.id,
            &entry.output,
            &made,
            &entry.cost,
            &revision,
            &station.id,
            &i16::from(entry.index),
            &entry.batch,
            &catalog,
            &items,
            &deltas,
            &sink,
            &tx_id,
            &entry.operation,
            &instance,
            &level,
            &durability,
        ],
    )
    .await
    .map_err(statement_failure)?;
    // Quests, achievements and profession progress consume this after the commit, once.
    let event = serde_json::json!({
        "world": 1, "character": who, "revision": revision, "station": station.id,
        "recipe": entry.recipe.id, "batch": entry.batch, "output": entry.output,
        "output_qty": made, "cost": entry.cost, "operation": entry.operation,
        "instance": instance, "upgrade_level": level, "durability": durability,
    });
    tx.execute(
        "INSERT INTO tbg_origins.outbox_events (operation_id, topic, payload_json)
         VALUES ($1::text::uuid, 'crafting.completed', $2::text::jsonb)",
        &[&op, &event.to_string()],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

pub(super) async fn apply(
    tx: &Transaction<'_>,
    req: &Request,
    station: &CraftingStationDef,
    plan: &Plan<'_>,
    revision: i64,
) -> Result<CraftResult, StorageError> {
    let who = req.character;
    let inputs: Vec<&str> = plan
        .goods
        .iter()
        .filter(|(_, d)| *d < 0)
        .map(|(id, _)| *id)
        .collect();
    let owned = goods::owned(tx, who, &inputs).await?;
    let short = plan
        .goods
        .iter()
        .filter(|(_, d)| *d < 0)
        .zip(&owned)
        .any(|((_, d), have)| i64::from(-*d) > *have);
    if short {
        return Ok(CraftResult::MissingItems);
    }
    // Inputs leave the bag before outputs fill it, so freed slots can take the product.
    let moved: Vec<(&str, i32)> = plan
        .goods
        .iter()
        .copied()
        .filter(|(_, d)| !(plan.weapon || plan.gear) || *d < 0)
        .collect();
    if !goods::apply(tx, who, &moved).await? {
        return Ok(CraftResult::InventoryFull);
    }
    let weapon = if plan.weapon || plan.gear {
        let capacity = goods::lock(tx, who).await?;
        let to = if plan.gear {
            armory::free_bag_slot(tx, who, capacity)
                .await?
                .map(armory::Destination::Bag)
        } else {
            armory::destination(tx, who, capacity).await?
        };
        let Some(to) = to else {
            return Ok(CraftResult::InventoryFull);
        };
        let item = req
            .hunting
            .catalog
            .items
            .get(&plan.recipe.output_item_id)
            .ok_or(StorageError::Incompatible)?;
        let key = armory::mint(tx, who, item, &to).await?;
        let durability =
            i32::try_from(item.max_durability).map_err(|_| StorageError::Incompatible)?;
        Some((key, 0, durability))
    } else {
        None
    };
    let operation = operation_id(who, revision)?;
    let charged = match charge(tx, who, station, (plan.cost, &plan.recipe.id), operation).await? {
        Ok(charged) => charged,
        Err(result) => return Ok(result),
    };
    let entry = Entry {
        recipe: plan.recipe,
        index: plan.index,
        batch: plan.batch,
        goods: &plan.goods,
        cost: plan.cost,
        operation: "craft",
        output: &plan.recipe.output_item_id,
        weapon,
    };
    record(tx, req, station, &entry, (revision, operation), charged).await?;
    Ok(CraftResult::Applied)
}
