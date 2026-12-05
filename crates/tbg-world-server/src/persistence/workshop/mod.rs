//! ECO03 Universal Crafting Core at a city counter: one PostgreSQL transaction per request,
//! the character's crafting revision as the operation identity, and a savepoint around every
//! craft so a refusal consumes nothing. The authority supplies the station and its reach.
//! ECO04: the same core makes individual weapons and upgrades and repairs carried ones.
//! ECO05: at the mount artisan it makes saddles and armor and services owned gear pieces.
//! ADR-0048: at the outfitter it makes the explorer's wear and services it by family.
mod craft;
mod plan;
mod receipts;
pub(crate) mod seed;
mod service;
mod view;

use super::{
    StorageError, armory, commit_failure, ground::goods, ground::rules::Hunting, statement_failure,
};
use std::sync::Arc;
use tbg_world_backend::content::{CraftingRecipeDef, CraftingStationDef, RecipeCategory};
use tbg_world_protocol::{CraftAction, CraftResult, CraftView};
use tokio_postgres::{Client, Transaction};

/// The crafting capabilities the authority found available at the counter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Counter {
    pub refine: bool,
    pub components: bool,
    /// ECO04: the armoury's tabs.
    pub weapons: bool,
    pub upgrade: bool,
    pub repair: bool,
    /// ECO05: a mount artisan: it crafts saddles and armor and services gear, not weapons.
    pub artisan: bool,
    pub gear: bool,
    /// ADR-0048: an outfitter: it crafts wear and services worn and bagged pieces.
    pub outfitter: bool,
    pub wear: bool,
}

impl Counter {
    /// An armoury counter: its views carry the belt the authority arms.
    pub(crate) fn armory(self) -> bool {
        !self.artisan && !self.outfitter && (self.weapons || self.upgrade || self.repair)
    }
}

pub(crate) struct Request {
    pub character: i64,
    pub epoch: u64,
    pub hunting: Arc<Hunting>,
    /// `None` when the request came from away from any station: history or a receipt only.
    pub station: Option<String>,
    pub counter: Counter,
    pub revision: u64,
    pub catalog: u32,
    pub action: CraftAction,
    /// ECO04: live wear of the carried weapons, recorded before anything is read or changed.
    pub wear: Vec<armory::Wear>,
    /// ECO05: every dinosaur coat with its public ordinal, for the coats a gear recipe fits.
    pub coats: Vec<(String, u16)>,
}

impl Request {
    fn station(&self) -> Option<&CraftingStationDef> {
        self.hunting.catalog.stations.get(self.station.as_deref()?)
    }

    fn served(&self, service: bool) -> Vec<&CraftingRecipeDef> {
        let Some(station) = &self.station else {
            return Vec::new();
        };
        self.hunting
            .catalog
            .recipes
            .values()
            .filter(|r| r.station_id.as_deref() == Some(station.as_str()))
            .filter(|r| r.category.is_some_and(RecipeCategory::service) == service)
            .collect()
    }

    /// The station's recipes in catalog order; a request names one by its position.
    fn recipes(&self) -> Vec<&CraftingRecipeDef> {
        self.served(false)
    }

    /// ECO04: the station's upgrade and repair recipes, found by the weapon they serve.
    fn services(&self) -> Vec<&CraftingRecipeDef> {
        self.served(true)
    }
}

/// Settle one craft or weapon service at the next revision inside a savepoint; anything but
/// `Applied` rolls back.
async fn attempt(
    tx: &mut Transaction<'_>,
    req: &Request,
    revision: i64,
) -> Result<CraftResult, StorageError> {
    let station = req.station().ok_or(StorageError::Incompatible)?;
    if matches!(
        req.action,
        CraftAction::Upgrade { .. } | CraftAction::Repair { .. }
    ) {
        let job = match service::resolve(tx, req, station).await? {
            Ok(job) => job,
            Err(result) => return Ok(result),
        };
        let savepoint = tx
            .savepoint("workshop_service")
            .await
            .map_err(statement_failure)?;
        let result = service::apply(&savepoint, req, station, &job, revision).await?;
        if result == CraftResult::Applied {
            savepoint.commit().await.map_err(statement_failure)?;
        } else {
            savepoint.rollback().await.map_err(statement_failure)?;
        }
        return Ok(result);
    }
    let recipes = req.recipes();
    let plan = match plan::resolve(req, station, &recipes) {
        Ok(plan) => plan,
        Err(result) => return Ok(result),
    };
    let savepoint = tx
        .savepoint("workshop_craft")
        .await
        .map_err(statement_failure)?;
    let result = craft::apply(&savepoint, req, station, &plan, revision).await?;
    if result == CraftResult::Applied {
        savepoint.commit().await.map_err(statement_failure)?;
    } else {
        savepoint.rollback().await.map_err(statement_failure)?;
    }
    Ok(result)
}

pub(crate) async fn perform(client: &mut Client, req: Request) -> Result<CraftView, StorageError> {
    let who = req.character;
    let mut tx = client.transaction().await.map_err(statement_failure)?;
    // The progression row serializes every bag, commerce and crafting change of a character.
    let capacity = goods::lock(&tx, who).await?;
    armory::record_wear(&tx, who, &req.wear).await?;
    let next = receipts::next_revision(&tx, who).await?;
    let mut page = (0, false, Vec::new(), Vec::new());
    let mut receipt = None;
    let result = match req.action {
        CraftAction::Inspect => CraftResult::Ready,
        CraftAction::History { page: index } => {
            page = receipts::page(&tx, who, index).await?;
            CraftResult::Ready
        }
        CraftAction::Receipt { revision } => {
            let revision = i64::try_from(revision).map_err(|_| StorageError::RejectedOperation)?;
            receipt = receipts::find(&tx, who, revision).await?;
            if receipt.is_some() {
                CraftResult::Ready
            } else {
                CraftResult::Stale
            }
        }
        CraftAction::Craft { .. } | CraftAction::Upgrade { .. } | CraftAction::Repair { .. } => {
            let expected =
                i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)?;
            let result = if expected < next {
                // A retry of a committed craft returns its receipt; other terms conflict.
                let (result, original) = receipts::replay(&tx, who, expected, &req).await?;
                receipt = original;
                result
            } else if expected > next {
                CraftResult::Stale
            } else {
                attempt(&mut tx, &req, expected).await?
            };
            if result == CraftResult::Applied && receipt.is_none() {
                receipt = receipts::find(&tx, who, expected).await?;
            }
            result
        }
    };
    let next = receipts::next_revision(&tx, who).await?;
    let (index, more, history, mut named) = page;
    let receipt = receipt.map(|(receipt, instance)| {
        named.extend(instance);
        receipt
    });
    let view = view::build(
        &tx,
        &req,
        (capacity, next, result),
        receipt,
        (index, more, history, named),
    )
    .await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(view)
}
