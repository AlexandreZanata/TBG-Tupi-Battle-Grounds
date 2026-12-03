//! Settle one craft inside the caller's savepoint. Lock order, shared with commerce, the bank
//! and loot: the character's progression and bag rows, then its wallet (only when the recipe
//! costs coins), then the receipt and the outbox event, published only after commit.
use super::{Request, goods, plan::Plan};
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
async fn charge(
    tx: &Transaction<'_>,
    who: i64,
    station: &CraftingStationDef,
    plan: &Plan<'_>,
    operation: Uuid128,
) -> Result<Result<Option<(String, &'static str)>, CraftResult>, StorageError> {
    if plan.cost == 0 {
        return Ok(Ok(None));
    }
    let op = monetary::Operation {
        id: operation,
        kind: "workshop_craft",
        world: 1,
    };
    let coins = Coins::new(plan.cost).map_err(|_| StorageError::Incompatible)?;
    let (charged, sink) = match station.fee_sink {
        FeeSink::SystemFee => (
            monetary::fee(tx, op, who, coins, &plan.recipe.id).await,
            "system_fee",
        ),
        FeeSink::Burn => (
            monetary::burn(tx, op, who, coins, &plan.recipe.id).await,
            "burn",
        ),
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

async fn record(
    tx: &Transaction<'_>,
    req: &Request,
    station: &CraftingStationDef,
    plan: &Plan<'_>,
    (revision, operation): (i64, Uuid128),
    charged: Option<(String, &str)>,
) -> Result<(), StorageError> {
    let who = req.character;
    let items: Vec<&str> = plan.goods.iter().map(|(id, _)| *id).collect();
    let deltas: Vec<i32> = plan.goods.iter().map(|(_, d)| *d).collect();
    let made = plan.goods.last().map_or(0, |(_, d)| *d);
    let catalog = i32::try_from(req.catalog).map_err(|_| StorageError::Incompatible)?;
    let (tx_id, sink) = charged.map_or((None, None), |(id, sink)| (Some(id), Some(sink)));
    let op = operation.to_hyphenated();
    tx.execute(
        "INSERT INTO tbg_origins.crafting_receipts (receipt_id, operation_id, world_id,
             character_id, recipe_id, output_item_id, output_qty, fee_paid, revision, station_id,
             recipe_index, batch, catalog_revision, items, item_deltas, cost_sink, tx_id)
         VALUES (gen_random_uuid(), $1::text::uuid, 1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11,
             $12, $13, $14, $15::text::uuid)",
        &[
            &op,
            &who,
            &plan.recipe.id,
            &plan.recipe.output_item_id,
            &made,
            &plan.cost,
            &revision,
            &station.id,
            &i16::from(plan.index),
            &plan.batch,
            &catalog,
            &items,
            &deltas,
            &sink,
            &tx_id,
        ],
    )
    .await
    .map_err(statement_failure)?;
    // Quests, achievements and profession progress consume this after the commit, once.
    let event = serde_json::json!({
        "world": 1, "character": who, "revision": revision, "station": station.id,
        "recipe": plan.recipe.id, "batch": plan.batch, "output": plan.recipe.output_item_id,
        "output_qty": made, "cost": plan.cost,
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
    if !goods::apply(tx, who, &plan.goods).await? {
        return Ok(CraftResult::InventoryFull);
    }
    let operation = operation_id(who, revision)?;
    let charged = match charge(tx, who, station, plan, operation).await? {
        Ok(charged) => charged,
        Err(result) => return Ok(result),
    };
    record(tx, req, station, plan, (revision, operation), charged).await?;
    Ok(CraftResult::Applied)
}
