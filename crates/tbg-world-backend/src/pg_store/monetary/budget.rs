//! Issuance budgets: a fixed pool authorized before any payout (a World Boss occurrence, an
//! event, a merchant). Checking and consuming the budget happen in the minting transaction.

use tokio_postgres::Transaction;

use super::{
    Operation, Outcome,
    postings::{Issuance, mint},
    replayed,
};
use crate::error::{BackendError, BackendResult};
use crate::monetary::MonetaryPolicy;
use crate::pg_store::map_pg_err;

/// Authorize a pool once. Opening the same key again with the same terms changes nothing.
pub async fn open_budget(
    tx: &Transaction<'_>,
    world: i64,
    key: &str,
    source: &str,
    authorized: i64,
) -> BackendResult<()> {
    if authorized <= 0 {
        return Err(BackendError::OutOfRange("budget must be positive".into()));
    }
    tx.execute(
        "INSERT INTO tbg_origins.issuance_budgets (budget_key, world_id, source, authorized)
         VALUES ($1, $2, $3, $4) ON CONFLICT (budget_key) DO NOTHING",
        &[&key, &world, &source, &authorized],
    )
    .await
    .map_err(|e| map_pg_err("open budget", e))?;
    let row = tx
        .query_one(
            "SELECT world_id, source, authorized FROM tbg_origins.issuance_budgets
             WHERE budget_key = $1",
            &[&key],
        )
        .await
        .map_err(|e| map_pg_err("read budget", e))?;
    let same = row.get::<_, i64>(0) == world
        && row.get::<_, String>(1) == source
        && row.get::<_, i64>(2) == authorized;
    if same {
        Ok(())
    } else {
        Err(BackendError::IdempotencyConflict(format!(
            "budget {key} exists with other terms"
        )))
    }
}

/// Pay one obligation from an open budget. The budget row is locked first; the payout and the
/// consumption commit together, and a beneficiary is paid at most once per budget.
pub async fn issue_from_budget(
    tx: &Transaction<'_>,
    policy: &MonetaryPolicy,
    operation: Operation<'_>,
    issuance: &Issuance<'_>,
) -> BackendResult<Outcome> {
    let key = issuance
        .budget
        .ok_or_else(|| BackendError::InvalidInput("budgeted issuance needs a budget".into()))?;
    let row = tx
        .query_opt(
            "SELECT world_id, source, authorized, issued, state FROM tbg_origins.issuance_budgets
             WHERE budget_key = $1 FOR UPDATE",
            &[&key],
        )
        .await
        .map_err(|e| map_pg_err("lock budget", e))?
        .ok_or_else(|| BackendError::NotFound(format!("budget {key}")))?;
    // A repeated payout is recognized before the remaining budget is checked.
    if replayed(tx, &operation).await? {
        return Ok(Outcome::Replayed);
    }
    let (world, source): (i64, String) = (row.get(0), row.get(1));
    let (authorized, issued, state): (i64, i64, String) = (row.get(2), row.get(3), row.get(4));
    if world != operation.world || source != issuance.source || state != "Open" {
        return Err(BackendError::InvalidState(format!(
            "budget {key} does not cover this payout"
        )));
    }
    let next = issued
        .checked_add(issuance.amount.get())
        .filter(|next| *next <= authorized)
        .ok_or_else(|| BackendError::InsufficientFunds {
            available: authorized - issued,
            required: issuance.amount.get(),
        })?;
    let outcome = mint(tx, policy, operation, issuance).await?;
    if let Outcome::Applied { .. } = outcome {
        tx.execute(
            "UPDATE tbg_origins.issuance_budgets SET issued = $2 WHERE budget_key = $1",
            &[&key, &next],
        )
        .await
        .map_err(|e| map_pg_err("consume budget", e))?;
    }
    Ok(outcome)
}

/// Stop further payouts; what was issued stays issued.
pub async fn close_budget(tx: &Transaction<'_>, key: &str) -> BackendResult<()> {
    tx.execute(
        "UPDATE tbg_origins.issuance_budgets SET state = 'Closed' WHERE budget_key = $1",
        &[&key],
    )
    .await
    .map_err(|e| map_pg_err("close budget", e))?;
    Ok(())
}
