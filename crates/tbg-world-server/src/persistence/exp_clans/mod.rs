//! Persist current clan permissions and replayable mutations on the bounded identity lane.

mod change;
mod create;
mod members;
mod model;
#[cfg(test)]
mod pg_test;
mod query;
mod tickets;

pub(crate) use model::{Command, Reply, Request, Status};

use super::{StorageError, commit_failure, statement_failure};
use model::Scope;
use query::TicketAudience;
use tokio_postgres::Client;

pub(super) async fn perform(client: &mut Client, request: Request) -> Result<Reply, StorageError> {
    let scope = Scope {
        world: request.world,
        actor: request.actor,
    };
    if scope.world <= 0 || scope.actor <= 0 {
        return Ok(Reply::with_status(Status::Invalid));
    }
    let tx = client.transaction().await.map_err(statement_failure)?;
    let reply = match request.command {
        Command::View { page } => query::view(&tx, scope, page).await?,
        Command::Search { query, page } => query::search(&tx, scope, &query, page).await?,
        Command::Invites { page } => {
            query::tickets(&tx, scope, page, TicketAudience::Received).await?
        }
        Command::Requests { page } => {
            query::tickets(&tx, scope, page, TicketAudience::Applications).await?
        }
        Command::Outgoing { page } => {
            query::tickets(&tx, scope, page, TicketAudience::Outgoing).await?
        }
        Command::History { page } => query::history(&tx, scope, page).await?,
        Command::Tags { characters } => query::tags(&tx, scope, &characters).await?,
        Command::Change {
            operation,
            revision,
            clan,
            change,
        } => change::perform(&tx, scope, operation, revision, clan.as_deref(), &change).await?,
    };
    tx.commit().await.map_err(commit_failure)?;
    Ok(reply)
}
