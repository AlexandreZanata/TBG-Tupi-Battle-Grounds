//! The recipient's private view of a station: its recipes with inputs, cost and availability,
//! the player's unreserved quantities, wallet and free slots, and the next operation revision.
//! ECO04: at the armoury, weapon recipes carry the model's profile and every carried weapon
//! is listed with what an upgrade and a repair would take and give now.
use super::{Request, armory, goods, service};
use crate::persistence::{StorageError, statement_failure};
use std::collections::BTreeSet;
use tbg_world_backend::content::{
    CraftingRecipeDef, DEFAULT_MAX_BATCH, RecipeCategory, RecipeStatus,
};
use tbg_world_protocol::{
    CraftGood, CraftReceipt, CraftRecipe, CraftResult, CraftView, ServiceQuote, WeaponCard,
    WeaponOffer,
};
use tokio_postgres::Transaction;

fn good(item: &str, qty: u32) -> CraftGood {
    CraftGood {
        item_id: item.to_owned(),
        quantity: u16::try_from(qty).unwrap_or(u16::MAX),
    }
}

fn row(req: &Request, recipe: &CraftingRecipeDef) -> CraftRecipe {
    let weapon = (recipe.category == Some(RecipeCategory::Weapons))
        .then(|| req.hunting.catalog.items.get(&recipe.output_item_id))
        .flatten();
    CraftRecipe {
        category: match recipe.category {
            Some(RecipeCategory::Components) => 2,
            Some(RecipeCategory::Weapons) => 3,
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
        stats: weapon.map(|item| armory::stats(item, 0)),
        max_durability: weapon.map_or(0, |item| u16::try_from(item.max_durability).unwrap_or(0)),
    }
}

fn offered(
    quote: Result<service::Quote<'_>, CraftResult>,
    upgrade: bool,
    req: &Request,
    card: &WeaponCard,
) -> Option<ServiceQuote> {
    let quote = quote.ok()?;
    let result = if upgrade {
        let item = req.hunting.catalog.items.get(&card.item_id)?;
        armory::stats(item, quote.level).damage
    } else {
        quote.durability
    };
    Some(ServiceQuote {
        inputs: quote
            .inputs
            .iter()
            .map(|(id, d)| good(id, d.unsigned_abs()))
            .collect(),
        cost: u32::try_from(quote.cost).unwrap_or(u32::MAX),
        result,
    })
}

/// Every carried weapon with its upgrade and repair quotes at this armoury.
fn offers(req: &Request, belt: &[WeaponCard]) -> Vec<WeaponOffer> {
    let Some(station) = req.station() else {
        return Vec::new();
    };
    let services = req.services();
    belt.iter()
        .map(|card| WeaponOffer {
            weapon: card.clone(),
            upgrade: offered(
                service::quote(req, station, &services, card, true),
                true,
                req,
                card,
            ),
            repair: offered(
                service::quote(req, station, &services, card, false),
                false,
                req,
                card,
            ),
        })
        .collect()
}

pub(super) async fn build(
    tx: &Transaction<'_>,
    req: &Request,
    (capacity, next, result): (i16, i64, CraftResult),
    receipt: Option<CraftReceipt>,
    (page, more, history, named): (u16, bool, Vec<CraftReceipt>, Vec<(u64, [u8; 16])>),
) -> Result<CraftView, StorageError> {
    let who = req.character;
    let recipes = req.recipes();
    let services = req.services();
    let items: Vec<&str> = recipes
        .iter()
        .flat_map(|r| {
            r.inputs.iter().map(|i| i.item_id.as_str()).chain(
                (r.category != Some(RecipeCategory::Weapons)).then_some(r.output_item_id.as_str()),
            )
        })
        .chain(
            services
                .iter()
                .flat_map(|r| r.inputs.iter().map(|i| i.item_id.as_str())),
        )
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
    // ECO04: the belt at an armoury, and the current card of every weapon a receipt names.
    let armory = req.counter.armory() && req.station.is_some();
    let mut cards = if armory || !named.is_empty() {
        armory::with_stats(armory::belt(tx, who).await?, &req.hunting)
    } else {
        Vec::new()
    };
    let services_view = if armory {
        offers(req, &cards)
    } else {
        Vec::new()
    };
    if !named.is_empty() {
        cards.extend(armory::with_stats(
            armory::stored(tx, who).await?,
            &req.hunting,
        ));
    }
    let attach = |mut r: CraftReceipt| {
        let instance = named
            .iter()
            .find(|(rev, _)| *rev == r.revision)
            .map(|(_, i)| *i);
        r.weapon = instance.and_then(|i| cards.iter().find(|c| c.instance == i).cloned());
        r
    };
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
        max_upgrade: station.and_then(|s| s.max_upgrade).unwrap_or(0),
        recipes: recipes.into_iter().map(|r| row(req, r)).collect(),
        services: services_view,
        stock,
        result,
        receipt: receipt.map(attach),
        page,
        more,
        history: history.into_iter().map(attach).collect(),
    })
}
