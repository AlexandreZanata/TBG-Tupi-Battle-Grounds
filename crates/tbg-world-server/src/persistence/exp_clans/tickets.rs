//! Issue, resolve and revoke bounded clan invitations and applications atomically.

use tbg_world_backend::{ids::Uuid128, social::GuildRole};
use tokio_postgres::Transaction;

use super::{
    change::{ClanLock, membership},
    model::{Scope, Status},
};
use crate::persistence::{StorageError, statement_failure};

pub(super) struct Ticket {
    pub id: String,
    pub clan: String,
    pub character: i64,
    pub issuer: i64,
    pub kind: String,
    pub state: String,
    pub expired: bool,
}

pub(super) async fn load(
    tx: &Transaction<'_>,
    world: i64,
    id: &str,
) -> Result<Option<Ticket>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT guild_id::text AS guild_id, character_id, issued_by, kind, state,
                    expires_at <= clock_timestamp() AS expired
             FROM tbg_origins.guild_tickets
             WHERE world_id = $1 AND ticket_id = $2::text::uuid",
            &[&world, &id],
        )
        .await
        .map_err(statement_failure)?;
    Ok(row.map(|row| Ticket {
        id: id.to_owned(),
        clan: row.get("guild_id"),
        character: row.get("character_id"),
        issuer: row.get("issued_by"),
        kind: row.get("kind"),
        state: row.get("state"),
        expired: row.get("expired"),
    }))
}

pub(super) async fn issue(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &ClanLock,
    character: i64,
    application: bool,
) -> Result<Status, StorageError> {
    let exists: bool = tx
        .query_one(
            "SELECT EXISTS(SELECT FROM tbg_origins.characters WHERE world_id = $1 AND character_id = $2)",
            &[&scope.world, &character],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    if !exists {
        return Ok(Status::NotFound);
    }
    if membership(tx, scope.world, character).await?.is_some() {
        return Ok(Status::AlreadyMember);
    }
    let kind = if application {
        "Application"
    } else {
        "Invitation"
    };
    tx.execute(
        "UPDATE tbg_origins.guild_tickets SET state = 'Expired'
         WHERE guild_id = $1::text::uuid AND character_id = $2 AND kind = $3
           AND state = 'Pending' AND expires_at <= clock_timestamp()",
        &[&clan.id, &character, &kind],
    )
    .await
    .map_err(statement_failure)?;
    if pending_at_capacity(tx, scope.world, &clan.id, character).await? {
        return Ok(Status::Full);
    }

    let id = Uuid128::random_v4()
        .map_err(|_| StorageError::Unavailable)?
        .to_hyphenated();
    let inserted = tx
        .execute(
            "INSERT INTO tbg_origins.guild_tickets (
                ticket_id, world_id, guild_id, character_id, issued_by, kind, expires_at
             )
             SELECT $1::text::uuid, $2, $3::text::uuid, $4, $5, $6,
                    clock_timestamp() + ticket_lifetime_seconds * interval '1 second'
             FROM tbg_origins.guild_rules WHERE world_id = $2
             ON CONFLICT DO NOTHING",
            &[&id, &scope.world, &clan.id, &character, &scope.actor, &kind],
        )
        .await
        .map_err(statement_failure)?;
    Ok(if inserted == 1 {
        Status::Ok
    } else {
        Status::Conflict
    })
}

async fn pending_at_capacity(
    tx: &Transaction<'_>,
    world: i64,
    clan: &str,
    character: i64,
) -> Result<bool, StorageError> {
    let row = tx
        .query_one(
            "SELECT (
                SELECT count(*) FROM tbg_origins.guild_tickets
                WHERE guild_id = $1::text::uuid AND state = 'Pending' AND expires_at > clock_timestamp()
             ) >= 64 OR (
                SELECT count(*) FROM tbg_origins.guild_tickets
                WHERE world_id = $2 AND character_id = $3
                  AND state = 'Pending' AND expires_at > clock_timestamp()
             ) >= 16",
            &[&clan, &world, &character],
        )
        .await
        .map_err(statement_failure)?;
    Ok(row.get(0))
}

pub(super) async fn admit(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &ClanLock,
    ticket: &Ticket,
) -> Result<Status, StorageError> {
    if ticket.kind == "Invitation" {
        let issuer = membership(tx, scope.world, ticket.issuer).await?;
        if !issuer.is_some_and(|(id, role)| id == clan.id && role.can_invite()) {
            return transition(tx, ticket, "Revoked").await.map(|status| {
                if status == Status::Ok {
                    Status::Forbidden
                } else {
                    status
                }
            });
        }
    }
    if membership(tx, scope.world, ticket.character)
        .await?
        .is_some()
    {
        return Ok(Status::AlreadyMember);
    }
    if super::change::member_count(tx, &clan.id).await? >= i64::from(clan.limit) {
        return Ok(Status::Full);
    }
    let result = transition(tx, ticket, "Accepted").await?;
    if result != Status::Ok {
        return Ok(result);
    }
    tx.execute(
        "INSERT INTO tbg_origins.guild_members (guild_id, world_id, character_id, role)
         VALUES ($1::text::uuid, $2, $3, 'Recruit')",
        &[&clan.id, &scope.world, &ticket.character],
    )
    .await
    .map_err(statement_failure)?;
    revoke_all(tx, scope.world, ticket.character).await?;
    Ok(Status::Ok)
}

pub(super) async fn transition(
    tx: &Transaction<'_>,
    ticket: &Ticket,
    state: &str,
) -> Result<Status, StorageError> {
    if ticket.state == "Expired" {
        return Ok(Status::Expired);
    }
    if ticket.state == "Pending" && ticket.expired {
        tx.execute(
            "UPDATE tbg_origins.guild_tickets SET state = 'Expired'
             WHERE ticket_id = $1::text::uuid AND state = 'Pending'",
            &[&ticket.id],
        )
        .await
        .map_err(statement_failure)?;
        return Ok(Status::Expired);
    }
    if ticket.state != "Pending" {
        return Ok(Status::Closed);
    }
    let changed = tx
        .execute(
            "UPDATE tbg_origins.guild_tickets SET state = $2 WHERE ticket_id = $1::text::uuid
               AND state = 'Pending' AND expires_at > clock_timestamp()",
            &[&ticket.id, &state],
        )
        .await
        .map_err(statement_failure)?;
    Ok(if changed == 1 {
        Status::Ok
    } else {
        Status::Expired
    })
}

pub(super) async fn revoke_all(
    tx: &Transaction<'_>,
    world: i64,
    character: i64,
) -> Result<(), StorageError> {
    tx.execute(
        "UPDATE tbg_origins.guild_tickets
         SET state = CASE WHEN expires_at <= clock_timestamp() THEN 'Expired' ELSE 'Revoked' END
         WHERE world_id = $1 AND character_id = $2 AND state = 'Pending'",
        &[&world, &character],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

pub(super) async fn revoke_issued(
    tx: &Transaction<'_>,
    clan: &str,
    character: i64,
) -> Result<(), StorageError> {
    tx.execute(
        "UPDATE tbg_origins.guild_tickets SET state = 'Revoked'
         WHERE guild_id = $1::text::uuid AND issued_by = $2
           AND kind = 'Invitation' AND state = 'Pending'",
        &[&clan, &character],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

pub(super) fn can_revoke(actor: i64, role: Option<GuildRole>, ticket: &Ticket) -> bool {
    ticket.kind == "Invitation"
        && (role == Some(GuildRole::Leader)
            || (role == Some(GuildRole::Officer) && ticket.issuer == actor))
}
