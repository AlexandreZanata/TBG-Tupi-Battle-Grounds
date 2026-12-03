//! Enforce clan role changes, departures and leadership under the locked clan revision.

use tbg_world_backend::social::GuildRole;
use tokio_postgres::Transaction;

use super::{
    change::{ClanLock, member_count, membership},
    model::{Scope, Status},
    tickets,
};
use crate::persistence::{StorageError, statement_failure};

async fn role_in(
    tx: &Transaction<'_>,
    world: i64,
    clan: &str,
    target: i64,
) -> Result<Option<GuildRole>, StorageError> {
    Ok(membership(tx, world, target)
        .await?
        .filter(|(id, _)| id == clan)
        .map(|(_, role)| role))
}

async fn write_role(
    tx: &Transaction<'_>,
    clan: &str,
    target: i64,
    role: &str,
) -> Result<(), StorageError> {
    let updated = tx
        .execute(
            "UPDATE tbg_origins.guild_members SET role = $3
             WHERE guild_id = $1::text::uuid AND character_id = $2",
            &[&clan, &target, &role],
        )
        .await
        .map_err(statement_failure)?;
    if updated == 1 {
        return Ok(());
    }
    Err(StorageError::Conflict)
}

async fn delete_member(tx: &Transaction<'_>, clan: &str, target: i64) -> Result<(), StorageError> {
    tx.execute(
        "DELETE FROM tbg_origins.guild_members WHERE guild_id = $1::text::uuid AND character_id = $2",
        &[&clan, &target],
    )
    .await
    .map_err(statement_failure)?;
    tickets::revoke_issued(tx, clan, target).await
}

pub(super) async fn remove(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &ClanLock,
    role: GuildRole,
    target: i64,
) -> Result<Status, StorageError> {
    let Some(target_role) = role_in(tx, scope.world, &clan.id, target).await? else {
        return Ok(Status::NotFound);
    };
    if target == scope.actor || !role.can_remove(target_role) {
        return Ok(Status::Forbidden);
    }
    delete_member(tx, &clan.id, target).await?;
    Ok(Status::Ok)
}

pub(super) async fn set_role(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &ClanLock,
    target: i64,
    label: &str,
) -> Result<Status, StorageError> {
    let label = match label {
        "officer" => "Officer",
        "member" => "Member",
        "recruit" => "Recruit",
        _ => return Ok(Status::Invalid),
    };
    let Some(target_role) = role_in(tx, scope.world, &clan.id, target).await? else {
        return Ok(Status::NotFound);
    };
    if target == scope.actor || target_role == GuildRole::Leader {
        return Ok(Status::Forbidden);
    }
    write_role(tx, &clan.id, target, label).await?;
    if target_role == GuildRole::Officer && label != "Officer" {
        tickets::revoke_issued(tx, &clan.id, target).await?;
    }
    Ok(Status::Ok)
}

pub(super) async fn transfer(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &ClanLock,
    target: i64,
) -> Result<Status, StorageError> {
    if target == scope.actor {
        return Ok(Status::Forbidden);
    }
    let Some(target_role) = role_in(tx, scope.world, &clan.id, target).await? else {
        return Ok(Status::NotFound);
    };
    if !matches!(target_role, GuildRole::Member | GuildRole::Officer) {
        return Ok(Status::Forbidden);
    }
    // The partial unique index requires the current leader to step down first.
    write_role(tx, &clan.id, scope.actor, "Officer").await?;
    write_role(tx, &clan.id, target, "Leader").await?;
    tx.execute(
        "UPDATE tbg_origins.guilds SET leader_id = $2 WHERE guild_id = $1::text::uuid",
        &[&clan.id, &target],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Status::Ok)
}

pub(super) async fn leave(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &ClanLock,
    role: GuildRole,
) -> Result<Status, StorageError> {
    if role == GuildRole::Leader {
        return Ok(Status::Forbidden);
    }
    delete_member(tx, &clan.id, scope.actor).await?;
    Ok(Status::Ok)
}

pub(super) async fn dissolve(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &ClanLock,
) -> Result<Status, StorageError> {
    if member_count(tx, &clan.id).await? != 1 {
        return Ok(Status::Forbidden);
    }
    tx.execute(
        "UPDATE tbg_origins.guilds SET state = 'Dissolved' WHERE guild_id = $1::text::uuid",
        &[&clan.id],
    )
    .await
    .map_err(statement_failure)?;
    delete_member(tx, &clan.id, scope.actor).await?;
    tx.execute(
        "UPDATE tbg_origins.guild_tickets SET state = 'Revoked'
         WHERE guild_id = $1::text::uuid AND state = 'Pending'",
        &[&clan.id],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Status::Ok)
}
