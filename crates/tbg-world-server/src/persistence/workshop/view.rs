//! The recipient's private view of a station: its recipes with inputs, cost and availability,
//! the player's unreserved quantities, wallet and free slots, and the next operation revision.
//! ECO04: at the armoury, weapon recipes carry the model's profile and every carried weapon
//! is listed with what an upgrade and a repair would take and give now. ECO05: at the mount
//! artisan, saddle and armor recipes carry their piece and the coats it fits, and the owner's
//! gear is listed with its quotes (never on a history page, so a view fits one frame).
//! ADR-0056: at the outfitter, wear recipes carry the piece's bonuses and every worn and
//! bagged wearable is listed with its quotes the same way.
use super::{Request, armory, goods, service};
use crate::persistence::{StorageError, mount_gear, outfit, statement_failure};
use std::collections::BTreeSet;
use tbg_world_backend::content::{
    CraftingRecipeDef, DEFAULT_MAX_BATCH, RecipeCategory, RecipeStatus,
};
use tbg_world_protocol::{
    CraftGood, CraftReceipt, CraftRecipe, CraftResult, CraftView, GEAR_INSTALLED, GearCard,
    GearOffer, GearRecipe, MAX_GEAR_FITS, MAX_GEAR_OFFERS, MAX_WEAR_OFFERS, ServiceQuote,
    WeaponCard, WeaponOffer, WearCard, WearMods, WearOffer,
};
use tokio_postgres::Transaction;

fn good(item: &str, qty: u32) -> CraftGood {
    CraftGood {
        item_id: item.to_owned(),
        quantity: u16::try_from(qty).unwrap_or(u16::MAX),
    }
}

/// A saddle or armor recipe's piece: its slot, base modifiers and every coat it fits.
fn gear_recipe(req: &Request, item: &str) -> Option<(GearRecipe, u16)> {
    let def = mount_gear::gear_def(&req.hunting.catalog, item)?;
    let fits = req
        .coats
        .iter()
        .filter(|(coat, _)| mount_gear::fits(&req.hunting.catalog, def, coat))
        .map(|(_, ordinal)| *ordinal)
        .take(MAX_GEAR_FITS)
        .collect();
    let piece = GearRecipe {
        slot: def.mount_slot?.ordinal(),
        mods: mount_gear::wire(mount_gear::modifiers(def, 0)),
        fits,
    };
    Some((piece, u16::try_from(def.max_durability).unwrap_or(u16::MAX)))
}

/// A wear recipe's piece: its bonuses as made and the bag slots it adds.
fn wear_recipe(req: &Request, item: &str) -> Option<(WearMods, u16)> {
    let (def, wear) = outfit::wear_def(&req.hunting.catalog, item)?;
    let mods = outfit::wire(outfit::modifiers(def, 0), wear.bag);
    Some((mods, u16::try_from(def.max_durability).unwrap_or(u16::MAX)))
}

/// The bonuses of a wearable after `level` upgrades.
fn wear_at(req: &Request, item: &str, level: u8) -> Option<WearMods> {
    let (def, wear) = outfit::wear_def(&req.hunting.catalog, item)?;
    Some(outfit::wire(outfit::modifiers(def, level), wear.bag))
}

fn row(req: &Request, recipe: &CraftingRecipeDef) -> CraftRecipe {
    let weapon = (recipe.category == Some(RecipeCategory::Weapons))
        .then(|| req.hunting.catalog.items.get(&recipe.output_item_id))
        .flatten();
    let gear = matches!(
        recipe.category,
        Some(RecipeCategory::Saddles | RecipeCategory::Armor)
    )
    .then(|| gear_recipe(req, &recipe.output_item_id))
    .flatten();
    let wear = (recipe.category == Some(RecipeCategory::Wear))
        .then(|| wear_recipe(req, &recipe.output_item_id))
        .flatten();
    CraftRecipe {
        category: match recipe.category {
            Some(RecipeCategory::Components) => 2,
            Some(RecipeCategory::Weapons) => 3,
            Some(RecipeCategory::Saddles) => 4,
            Some(RecipeCategory::Armor) => 5,
            Some(RecipeCategory::Consumables) => 6,
            Some(RecipeCategory::Wear) => 7,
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
        max_durability: weapon
            .map(|item| u16::try_from(item.max_durability).unwrap_or(0))
            .or(gear.as_ref().map(|(_, durability)| *durability))
            .or(wear.map(|(_, durability)| durability))
            .unwrap_or(0),
        gear: gear.map(|(piece, _)| piece),
        wear: wear.map(|(mods, _)| mods),
    }
}

/// A weapon upgrade quotes the damage it reaches, a gear or wear upgrade the level; a repair
/// the durability.
fn offered(
    quote: Result<service::Quote<'_>, CraftResult>,
    upgrade: bool,
    req: &Request,
    item_id: &str,
) -> Option<ServiceQuote> {
    let quote = quote.ok()?;
    let piece = mount_gear::gear_def(&req.hunting.catalog, item_id).is_some()
        || outfit::wear_def(&req.hunting.catalog, item_id).is_some();
    let result = match (upgrade, piece) {
        (true, true) => u16::from(quote.level),
        (true, false) => {
            let item = req.hunting.catalog.items.get(item_id)?;
            armory::stats(item, quote.level).damage
        }
        (false, _) => quote.durability,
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
        .map(|card| {
            let piece = service::Piece::from(card);
            WeaponOffer {
                weapon: card.clone(),
                upgrade: offered(
                    service::quote(req, station, &services, &piece, true),
                    true,
                    req,
                    &card.item_id,
                ),
                repair: offered(
                    service::quote(req, station, &services, &piece, false),
                    false,
                    req,
                    &card.item_id,
                ),
            }
        })
        .collect()
}

/// ECO05: the owner's gear at the mount artisan, installed pieces first, with what an upgrade
/// and a repair would take and give now.
fn gear_offers(req: &Request, cards: &[GearCard]) -> Vec<GearOffer> {
    let Some(station) = req.station() else {
        return Vec::new();
    };
    let services = req.services();
    cards
        .iter()
        .take(MAX_GEAR_OFFERS)
        .map(|card| {
            let piece = service::Piece::from(card);
            let upgrade = service::quote(req, station, &services, &piece, true);
            let upgraded = upgrade.as_ref().ok().and_then(|q| {
                let def = mount_gear::gear_def(&req.hunting.catalog, &card.item_id)?;
                Some(mount_gear::wire(mount_gear::modifiers(def, q.level)))
            });
            GearOffer {
                card: card.clone(),
                upgrade: offered(upgrade, true, req, &card.item_id),
                upgraded,
                repair: offered(
                    service::quote(req, station, &services, &piece, false),
                    false,
                    req,
                    &card.item_id,
                ),
            }
        })
        .filter(|o| o.upgrade.is_some() == o.upgraded.is_some())
        .collect()
}

/// ADR-0056: the explorer's wear at the outfitter, worn pieces first, with what an upgrade and
/// a repair would take and give now.
fn wear_offers(req: &Request, cards: &[WearCard]) -> Vec<WearOffer> {
    let Some(station) = req.station() else {
        return Vec::new();
    };
    let services = req.services();
    // Only the families this counter services: another counter's piece has nothing to quote
    // here and would read as finished.
    cards
        .iter()
        .filter(|card| {
            services
                .iter()
                .any(|r| service::serves(req, r, &card.item_id))
        })
        .take(MAX_WEAR_OFFERS)
        .map(|card| {
            let piece = service::Piece::from(card);
            let upgrade = service::quote(req, station, &services, &piece, true);
            let upgraded = upgrade
                .as_ref()
                .ok()
                .and_then(|q| wear_at(req, &card.item_id, q.level));
            WearOffer {
                card: card.clone(),
                upgrade: offered(upgrade, true, req, &card.item_id),
                upgraded,
                repair: offered(
                    service::quote(req, station, &services, &piece, false),
                    false,
                    req,
                    &card.item_id,
                ),
            }
        })
        .filter(|o| o.upgrade.is_some() == o.upgraded.is_some())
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
    // ECO05: the artisan's gear, and the current card of every piece a receipt names.
    let artisan = req.counter.artisan && req.station.is_some();
    let gear = if artisan || !named.is_empty() {
        let mut gear = mount_gear::with_catalog(mount_gear::cards(tx, who).await?, &req.hunting);
        // Installed pieces come first already; a receipt's piece keeps its place.
        gear.sort_by_key(|c| c.place != GEAR_INSTALLED);
        gear
    } else {
        Vec::new()
    };
    let gear_services = if artisan && history.is_empty() {
        gear_offers(req, &gear)
    } else {
        Vec::new()
    };
    // ADR-0056: the outfitter's wear, and the current card of every piece a receipt names.
    let outfitter = req.counter.outfitter && req.station.is_some();
    let wear = if outfitter || !named.is_empty() {
        outfit::with_catalog(outfit::cards(tx, who).await?, &req.hunting)
    } else {
        Vec::new()
    };
    let wear_services = if outfitter && history.is_empty() {
        wear_offers(req, &wear)
    } else {
        Vec::new()
    };
    let attach = |mut r: CraftReceipt| {
        let instance = named
            .iter()
            .find(|(rev, _)| *rev == r.revision)
            .map(|(_, i)| *i);
        r.weapon = instance.and_then(|i| cards.iter().find(|c| c.instance == i).cloned());
        r.gear = instance.and_then(|i| gear.iter().find(|c| c.instance == i).cloned());
        r.wear = instance.and_then(|i| wear.iter().find(|c| c.instance == i).cloned());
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
        gear_services,
        wear_services,
        stock,
        result,
        receipt: receipt.map(attach),
        page,
        more,
        history: history.into_iter().map(attach).collect(),
    })
}
