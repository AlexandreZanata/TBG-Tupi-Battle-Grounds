//! Turn a craft request into the authority's terms: the catalog recipe, the batch, every good
//! moved and the coin cost, with checked arithmetic. Client values are never used as terms.
use super::Request;
use tbg_world_backend::content::{
    CraftingRecipeDef, CraftingStationDef, DEFAULT_MAX_BATCH, RecipeCategory, RecipeStatus,
};
use tbg_world_protocol::{CraftAction, CraftResult};

pub(super) struct Plan<'a> {
    pub recipe: &'a CraftingRecipeDef,
    pub index: u8,
    pub batch: i32,
    /// The player's side: inputs consumed (-) and outputs received (+).
    pub goods: Vec<(&'a str, i32)>,
    pub cost: i64,
    /// ECO04: the output is one individual weapon, minted instead of stacked.
    pub weapon: bool,
    /// ECO05: the output is one individual saddle or armor piece, minted into the bag;
    /// ADR-0048: likewise one piece of explorer wear.
    pub gear: bool,
}

pub(super) fn resolve<'a>(
    req: &Request,
    station: &CraftingStationDef,
    recipes: &[&'a CraftingRecipeDef],
) -> Result<Plan<'a>, CraftResult> {
    let CraftAction::Craft { recipe, batch } = req.action else {
        return Err(CraftResult::Ready);
    };
    // Only the recipe list the player viewed is honoured.
    if req.catalog != req.hunting.catalog.revision {
        return Err(CraftResult::RecipeChanged);
    }
    let def = *recipes
        .get(usize::from(recipe))
        .ok_or(CraftResult::RecipeChanged)?;
    let weapon = def.category == Some(RecipeCategory::Weapons);
    let gear = matches!(
        def.category,
        Some(RecipeCategory::Saddles | RecipeCategory::Armor | RecipeCategory::Wear)
    );
    let open = match def.category {
        Some(RecipeCategory::Refinement) => req.counter.refine,
        Some(RecipeCategory::Components) => req.counter.components,
        Some(RecipeCategory::Weapons) => req.counter.weapons,
        Some(RecipeCategory::Saddles | RecipeCategory::Armor) => req.counter.gear,
        Some(RecipeCategory::Wear) => req.counter.wear,
        _ => false,
    };
    if def.status != RecipeStatus::Available || !open {
        return Err(CraftResult::Unavailable);
    }
    // One piece per operation: each is an individual with its own identity.
    if batch > station.max_batch.unwrap_or(DEFAULT_MAX_BATCH) || ((weapon || gear) && batch != 1) {
        return Err(CraftResult::BatchTooLarge);
    }
    let batch = i32::from(batch);
    let times = |qty: u32| {
        i32::try_from(qty)
            .ok()
            .and_then(|q| q.checked_mul(batch))
            .ok_or(CraftResult::BatchTooLarge)
    };
    let mut goods = Vec::with_capacity(def.inputs.len() + 1);
    for input in &def.inputs {
        goods.push((input.item_id.as_str(), -times(input.qty)?));
    }
    goods.push((def.output_item_id.as_str(), times(def.output_qty)?));
    let cost = def
        .cost_tokens
        .checked_mul(i64::from(batch))
        .ok_or(CraftResult::BatchTooLarge)?;
    Ok(Plan {
        recipe: def,
        index: recipe,
        batch,
        goods,
        cost,
        weapon,
        gear,
    })
}
