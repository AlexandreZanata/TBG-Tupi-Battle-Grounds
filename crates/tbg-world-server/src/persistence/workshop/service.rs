//! ECO04 weapon service at the armoury: upgrade one carried instance by a level or repair it
//! to full, consuming materials and coins in the caller's savepoint. The instance keeps its
//! id, owner and provenance; an upgrade keeps its wear, a repair bumps its repair generation
//! so wear measured before it can never be applied after it.
use super::{
    Request, armory,
    craft::{self, Entry, operation_id},
    goods,
};
use crate::persistence::{StorageError, statement_failure};
use tbg_world_backend::{
    content::{CraftingRecipeDef, CraftingStationDef, RecipeCategory, RecipeStatus},
    equipment::repair_cost_tokens,
};
use tbg_world_protocol::{CraftAction, CraftResult, WeaponCard};
use tokio_postgres::Transaction;

/// What one service of a weapon takes and gives now.
#[derive(Clone, Debug)]
pub(super) struct Quote<'a> {
    pub recipe: &'a CraftingRecipeDef,
    pub index: u8,
    /// Materials consumed (negative deltas).
    pub inputs: Vec<(&'a str, i32)>,
    pub cost: i64,
    pub level: u8,
    pub durability: u16,
}

/// The upgrade (`upgrade`) or repair of `card` at this station, or why it cannot be served.
/// The view shows exactly what a request would settle.
pub(super) fn quote<'a>(
    req: &Request,
    station: &CraftingStationDef,
    services: &[&'a CraftingRecipeDef],
    card: &WeaponCard,
    upgrade: bool,
) -> Result<Quote<'a>, CraftResult> {
    let category = if upgrade {
        RecipeCategory::Upgrade
    } else {
        RecipeCategory::Repair
    };
    let (index, recipe) = services
        .iter()
        .enumerate()
        .find(|(_, r)| r.category == Some(category) && r.output_item_id == card.item_id)
        .ok_or(CraftResult::Unavailable)?;
    let open = if upgrade {
        req.counter.upgrade
    } else {
        req.counter.repair
    };
    if recipe.status != RecipeStatus::Available || !open {
        return Err(CraftResult::Unavailable);
    }
    let (times, level, durability, cost) = if upgrade {
        if card.upgrade >= station.max_upgrade.unwrap_or(0) {
            return Err(CraftResult::MaxLevel);
        }
        // Each level costs the recipe times the level being reached.
        let next = card.upgrade + 1;
        let cost = recipe.cost_tokens * i64::from(next);
        (i32::from(next), next, card.durability, cost)
    } else {
        if card.durability >= card.max_durability {
            return Err(CraftResult::NotDamaged);
        }
        // BE006: one coin per ten missing points, times the recipe's rate (0 is free).
        let missing =
            repair_cost_tokens(u32::from(card.durability), u32::from(card.max_durability));
        (
            1,
            card.upgrade,
            card.max_durability,
            recipe.cost_tokens * missing,
        )
    };
    let inputs = recipe
        .inputs
        .iter()
        .map(|i| {
            i32::try_from(i.qty)
                .ok()
                .and_then(|q| q.checked_mul(times))
                .map(|q| (i.item_id.as_str(), -q))
                .ok_or(CraftResult::BatchTooLarge)
        })
        .collect::<Result<_, _>>()?;
    Ok(Quote {
        recipe,
        index: u8::try_from(index).unwrap_or(u8::MAX),
        inputs,
        cost,
        level,
        durability,
    })
}

/// The service a request names: one of the player's own carried, unreserved weapons.
pub(super) struct Job<'a> {
    pub card: WeaponCard,
    pub quote: Quote<'a>,
    pub upgrade: bool,
}

pub(super) async fn resolve<'a>(
    tx: &Transaction<'_>,
    req: &'a Request,
    station: &CraftingStationDef,
) -> Result<Result<Job<'a>, CraftResult>, StorageError> {
    let (instance, upgrade) = match req.action {
        CraftAction::Upgrade { instance } => (instance, true),
        CraftAction::Repair { instance } => (instance, false),
        _ => return Ok(Err(CraftResult::Ready)),
    };
    if req.catalog != req.hunting.catalog.revision {
        return Ok(Err(CraftResult::RecipeChanged));
    }
    // Wear was recorded first, so the card's durability is the live one.
    let belt = armory::belt(tx, req.character).await?;
    let Some(card) = belt.into_iter().find(|c| c.instance == instance) else {
        return Ok(Err(CraftResult::NotOwned));
    };
    let services = req.services();
    Ok(
        quote(req, station, &services, &card, upgrade).map(|quote| Job {
            card,
            quote,
            upgrade,
        }),
    )
}

pub(super) async fn apply(
    tx: &Transaction<'_>,
    req: &Request,
    station: &CraftingStationDef,
    job: &Job<'_>,
    revision: i64,
) -> Result<CraftResult, StorageError> {
    let who = req.character;
    let items: Vec<&str> = job.quote.inputs.iter().map(|(id, _)| *id).collect();
    let owned = goods::owned(tx, who, &items).await?;
    if job
        .quote
        .inputs
        .iter()
        .zip(&owned)
        .any(|((_, d), have)| i64::from(-*d) > *have)
    {
        return Ok(CraftResult::MissingItems);
    }
    if !goods::apply(tx, who, &job.quote.inputs).await? {
        return Ok(CraftResult::MissingItems);
    }
    let key = armory::instance_text(job.card.instance);
    // Guarded by the state the quote saw: a concurrent change makes this a refusal.
    let changed = if job.upgrade {
        tx.execute(
            "UPDATE tbg_origins.item_instances SET upgrade_level = $3, updated_at = clock_timestamp()
             WHERE world_id = 1 AND owner_character_id = $1 AND instance_id = $2::text::uuid
               AND location_kind = 'Inventory' AND upgrade_level = $4",
            &[
                &who,
                &key,
                &i16::from(job.quote.level),
                &i16::from(job.card.upgrade),
            ],
        )
        .await
    } else {
        tx.execute(
            "UPDATE tbg_origins.item_instances
             SET durability = max_durability, maintenance = maintenance + 1,
                 updated_at = clock_timestamp()
             WHERE world_id = 1 AND owner_character_id = $1 AND instance_id = $2::text::uuid
               AND location_kind = 'Inventory' AND maintenance = $3",
            &[
                &who,
                &key,
                &i32::try_from(job.card.repairs).unwrap_or(i32::MAX),
            ],
        )
        .await
    }
    .map_err(statement_failure)?;
    if changed != 1 {
        return Ok(CraftResult::NotOwned);
    }
    let operation = operation_id(who, revision)?;
    let charged = match craft::charge(
        tx,
        who,
        station,
        (job.quote.cost, &job.quote.recipe.id),
        operation,
    )
    .await?
    {
        Ok(charged) => charged,
        Err(result) => return Ok(result),
    };
    let entry = Entry {
        recipe: job.quote.recipe,
        index: job.quote.index,
        batch: 1,
        goods: &job.quote.inputs,
        cost: job.quote.cost,
        operation: if job.upgrade { "upgrade" } else { "repair" },
        weapon: Some((
            key,
            i16::from(job.quote.level),
            i32::from(job.quote.durability),
        )),
    };
    craft::record(tx, req, station, &entry, (revision, operation), charged).await?;
    Ok(CraftResult::Applied)
}
