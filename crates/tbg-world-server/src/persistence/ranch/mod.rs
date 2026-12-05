//! ADR-0052 dinosaur commerce at a ranch counter: one PostgreSQL transaction per request, the
//! character's ranch revision as the operation identity, lazy restock under the family row
//! lock, and a savepoint around every purchase so a refusal changes nothing. The authority
//! supplies the ranch and its reach; nothing here runs inside the simulation tick.
mod board;
mod purchase;
mod receipts;
mod restock;
pub(crate) mod seed;

use super::{StorageError, commit_failure, ground::goods, ground::rules::Hunting};
use super::{schema::CatalogBinding, statement_failure};
use std::sync::Arc;
use tbg_world_backend::content::RanchDef;
use tbg_world_core::RosterEntry;
use tbg_world_protocol::{RanchAction, RanchBoard, RanchResult, RanchView};
use tokio_postgres::{Client, Transaction};

pub(crate) struct Request {
    pub character: i64,
    pub epoch: u64,
    pub hunting: Arc<Hunting>,
    pub ranch: String,
    pub revision: u64,
    pub action: RanchAction,
}

/// What a request produced: the buyer's view, the public board after it, and the individual
/// the authority must admit to the live roster when a purchase committed.
pub(crate) struct Outcome {
    pub view: RanchView,
    pub board: RanchBoard,
    pub admitted: Option<RosterEntry>,
}

fn ranch<'a>(hunting: &'a Hunting, id: &str) -> Result<&'a RanchDef, StorageError> {
    hunting
        .catalog
        .ranches
        .get(id)
        .ok_or(StorageError::Incompatible)
}

/// The stable key of a refusal in the merchant's aggregate rejection counters.
fn refusal(result: RanchResult) -> Option<&'static str> {
    Some(match result {
        RanchResult::Ready | RanchResult::Applied => return None,
        RanchResult::Stale => "stale",
        RanchResult::OfferChanged => "offer_changed",
        RanchResult::Sold => "sold",
        RanchResult::InsufficientFunds => "insufficient_funds",
        RanchResult::MissingItems => "missing_items",
        RanchResult::RosterFull => "roster_full",
        RanchResult::Conflict => "conflict",
        RanchResult::Unavailable => "unavailable",
    })
}

async fn count_refusal(
    tx: &Transaction<'_>,
    ranch: &str,
    reason: &str,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.merchant_rejections (world_id, merchant_id, day, reason, count)
         VALUES (1, $1, current_date, $2, 1)
         ON CONFLICT (world_id, merchant_id, day, reason)
         DO UPDATE SET count = merchant_rejections.count + 1",
        &[&ranch, &reason],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn buy(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    def: &RanchDef,
    req: &Request,
    next: i64,
) -> Result<
    (
        RanchResult,
        Option<RosterEntry>,
        Option<tbg_world_protocol::RanchReceipt>,
    ),
    StorageError,
> {
    let RanchAction::Buy {
        instance,
        price,
        payment,
    } = req.action
    else {
        return Ok((RanchResult::Ready, None, None));
    };
    let who = req.character;
    let expected = i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)?;
    if expected < next {
        // A retry of a committed purchase returns its receipt; other terms conflict.
        let (result, original) = receipts::replay(tx, who, expected, instance).await?;
        return Ok((result, None, original));
    }
    if expected > next {
        return Ok((RanchResult::Stale, None, None));
    }
    let terms = purchase::Terms {
        who,
        revision: expected,
        instance,
        price,
        payment,
    };
    let (result, admitted) = purchase::attempt(tx, binding, def, &terms).await?;
    let receipt = if result == RanchResult::Applied {
        receipts::find(tx, who, expected).await?
    } else {
        None
    };
    Ok((result, admitted, receipt))
}

pub(in crate::persistence) async fn perform(
    client: &mut Client,
    binding: &CatalogBinding,
    req: Request,
) -> Result<Outcome, StorageError> {
    let def = ranch(&req.hunting, &req.ranch)?;
    let who = req.character;
    let tx = client.transaction().await.map_err(statement_failure)?;
    // The progression row serializes every bag, commerce and ranch change of this character.
    goods::lock(&tx, who).await?;
    restock::run(&tx, binding, def).await?;
    let next = receipts::next_revision(&tx, who).await?;
    let (result, admitted, receipt) = buy(&tx, binding, def, &req, next).await?;
    if let Some(reason) = refusal(result) {
        count_refusal(&tx, &def.id, reason).await?;
    }
    let next = receipts::next_revision(&tx, who).await?;
    let view = board::private(&tx, def, who, (req.epoch, next), result, receipt).await?;
    let board = board::public(&tx, binding, def).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(Outcome {
        view,
        board,
        admitted,
    })
}

/// The off-tick restock pass and the board every visitor of the ranch's region receives.
pub(in crate::persistence) async fn refresh(
    client: &mut Client,
    binding: &CatalogBinding,
    hunting: &Hunting,
    id: &str,
) -> Result<RanchBoard, StorageError> {
    let def = ranch(hunting, id)?;
    let tx = client.transaction().await.map_err(statement_failure)?;
    restock::run(&tx, binding, def).await?;
    let board = board::public(&tx, binding, def).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(board)
}
