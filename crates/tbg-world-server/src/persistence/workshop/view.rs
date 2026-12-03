//! The recipient's private view of a station: its recipes with inputs, cost and availability,
//! the player's unreserved quantities, wallet and free slots, and the next operation revision.
use super::{Request, goods};
use crate::persistence::{StorageError, statement_failure};
use std::collections::BTreeSet;
use tbg_world_backend::content::{
    CraftingRecipeDef, DEFAULT_MAX_BATCH, RecipeCategory, RecipeStatus,
};
use tbg_world_protocol::{CraftGood, CraftReceipt, CraftRecipe, CraftResult, CraftView};
use tokio_postgres::Transaction;

fn good(item: &str, qty: u32) -> CraftGood {
    CraftGood {
        item_id: item.to_owned(),
        quantity: u16::try_from(qty).unwrap_or(u16::MAX),
    }
}

fn row(recipe: &CraftingRecipeDef) -> CraftRecipe {
    CraftRecipe {
        category: match recipe.category {
            Some(RecipeCategory::Components) => 2,
            _ => 1,
        },
        status: match recipe.status {
            RecipeStatus::Available => 0,
            RecipeStatus::AwaitingSource => 1,
            RecipeStatus::Disabled => 2,
        },
        output: good(&recipe.output_item_id, recipe.output_qty),
        cost: u32::try_from(recipe.cost_tokens).unwrap_or(u32::MAX),
        inputs: recipe
            .inputs
            .iter()
            .map(|i| good(&i.item_id, i.qty))
            .collect(),
    }
}

pub(super) async fn build(
    tx: &Transaction<'_>,
    req: &Request,
    capacity: i16,
    next: i64,
    result: CraftResult,
    receipt: Option<CraftReceipt>,
    (page, more, history): (u16, bool, Vec<CraftReceipt>),
) -> Result<CraftView, StorageError> {
    let who = req.character;
    let recipes = req.recipes();
    let items: Vec<&str> = recipes
        .iter()
        .flat_map(|r| {
            r.inputs
                .iter()
                .map(|i| i.item_id.as_str())
                .chain([r.output_item_id.as_str()])
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let owned = goods::owned(tx, who, &items).await?;
    let stock = items
        .iter()
        .zip(owned)
        .map(|(item, qty)| CraftGood {
            item_id: (*item).to_owned(),
            quantity: u16::try_from(qty.max(0)).unwrap_or(u16::MAX),
        })
        .collect();
    let row_ = tx
        .query_one(
            "SELECT (SELECT available FROM tbg_origins.wallet_accounts
                     WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'),
                    (SELECT economy_revision FROM tbg_origins.wallet_accounts
                     WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'),
                    (SELECT count(*) FROM tbg_origins.inventory_slots
                     WHERE world_id = 1 AND character_id = $1)",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let (Some(wallet), Some(wallet_revision)) =
        (row_.get::<_, Option<i64>>(0), row_.get::<_, Option<i64>>(1))
    else {
        return Err(StorageError::Incompatible);
    };
    let used: i64 = row_.get(2);
    let station = req.station();
    Ok(CraftView {
        epoch: req.epoch,
        station: station.map_or_else(String::new, |s| s.id.clone()),
        catalog: req.hunting.catalog.revision,
        revision: next as u64,
        wallet: wallet as u64,
        wallet_revision: wallet_revision as u64,
        free_slots: u16::try_from((i64::from(capacity) - used).max(0)).unwrap_or(0),
        max_batch: station.map_or(0, |s| s.max_batch.unwrap_or(DEFAULT_MAX_BATCH)),
        recipes: recipes.into_iter().map(row).collect(),
        stock,
        result,
        receipt,
        page,
        more,
        history,
    })
}
