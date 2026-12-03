//! Project only the bounded guild data visible to the current requester.

use tokio_postgres::{Row, Transaction};

use super::model::{
    Clan, HistoryView, Member, PublicClan, Reply, Scope, Status, TagView, TicketView, role_on_wire,
};
use crate::persistence::{StorageError, statement_failure};

const PAGE_SIZE: usize = 3;
const PAGE_LIMIT: i64 = PAGE_SIZE as i64 + 1;
const MAX_TAG_LOOKUP: usize = 20;

fn offset(page: u16) -> i64 {
    i64::from(page) * PAGE_SIZE as i64
}

fn page(mut rows: Vec<Row>) -> (bool, Vec<Row>) {
    let more = rows.len() > PAGE_SIZE;
    rows.truncate(PAGE_SIZE);
    (more, rows)
}

pub(super) async fn current(
    tx: &Transaction<'_>,
    scope: Scope,
) -> Result<Option<Clan>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT g.guild_id::text AS id, g.name, COALESCE(g.tag, '') AS tag,
                    g.score, g.member_limit, g.applications_open, g.revision, g.description,
                    g.emblem, g.founder_id, g.leader_id, actor.role, g.experience,
                    extract(epoch FROM g.created_at)::bigint AS created_at
             FROM tbg_origins.guild_members actor
             JOIN tbg_origins.guilds g USING (world_id, guild_id)
             WHERE actor.world_id = $1 AND actor.character_id = $2 AND g.state = 'Active'",
            &[&scope.world, &scope.actor],
        )
        .await
        .map_err(statement_failure)?;
    row.as_ref().map(decode_clan).transpose()
}

pub(super) async fn view(
    tx: &Transaction<'_>,
    scope: Scope,
    page_number: u16,
) -> Result<Reply, StorageError> {
    let mut reply = Reply::with_status(Status::Ok);
    let Some(before) = current(tx, scope).await? else {
        return Ok(reply);
    };
    let rows = tx
        .query(
            "SELECT member.character_id,
                    COALESCE(character.display_name, 'Character ' || member.character_id) AS name,
                    member.role
             FROM tbg_origins.guild_members actor
             JOIN tbg_origins.guilds g USING (world_id, guild_id)
             JOIN tbg_origins.guild_members member USING (world_id, guild_id)
             LEFT JOIN tbg_origins.account_characters character
               ON character.world_id = member.world_id AND character.character_id = member.character_id
             WHERE actor.world_id = $1 AND actor.character_id = $2 AND g.state = 'Active'
               AND g.guild_id = $3::text::uuid
             ORDER BY member.character_id OFFSET $4 LIMIT $5",
            &[&scope.world, &scope.actor, &before.public.id, &offset(page_number), &PAGE_LIMIT],
        )
        .await
        .map_err(statement_failure)?;
    reply.clan = current(tx, scope).await?;
    if reply.clan.as_ref().is_some_and(|after| {
        after.public.id == before.public.id && after.public.revision == before.public.revision
    }) {
        let (more, rows) = page(rows);
        reply.more = more;
        reply.members = rows
            .iter()
            .map(|row| {
                Ok(Member {
                    character: row.get("character_id"),
                    name: row.get("name"),
                    role: role_on_wire(row.get("role"))?,
                })
            })
            .collect::<Result<_, StorageError>>()?;
    }
    Ok(reply)
}

pub(super) async fn search(
    tx: &Transaction<'_>,
    scope: Scope,
    query: &str,
    page_number: u16,
) -> Result<Reply, StorageError> {
    if query.len() > 32 || query.chars().any(char::is_control) {
        return Ok(Reply::with_status(Status::Invalid));
    }
    let rows = tx
        .query(
            "SELECT guild_id::text AS id, name, COALESCE(tag, '') AS tag, score,
                    member_limit, applications_open, revision
             FROM tbg_origins.guilds
             WHERE world_id = $1 AND state = 'Active'
               AND (strpos(lower(name), lower($2)) > 0 OR strpos(tag, upper($2)) > 0)
             ORDER BY score DESC, guild_id OFFSET $3 LIMIT $4",
            &[
                &scope.world,
                &query.trim(),
                &offset(page_number),
                &PAGE_LIMIT,
            ],
        )
        .await
        .map_err(statement_failure)?;
    let (more, rows) = page(rows);
    let mut reply = Reply::with_status(Status::Ok);
    reply.more = more;
    reply.clans = rows.iter().map(decode_public).collect();
    Ok(reply)
}

#[derive(Clone, Copy)]
pub(super) enum TicketAudience {
    Received = 1,
    Applications = 2,
    Outgoing = 3,
}

pub(super) async fn tickets(
    tx: &Transaction<'_>,
    scope: Scope,
    page_number: u16,
    audience: TicketAudience,
) -> Result<Reply, StorageError> {
    let rows = tx
        .query(
            "SELECT ticket.ticket_id::text AS id, g.guild_id::text AS clan, g.name,
                    COALESCE(g.tag, '') AS tag, ticket.character_id, g.revision,
                    extract(epoch FROM ticket.expires_at)::bigint AS expires
             FROM tbg_origins.guild_tickets ticket
             JOIN tbg_origins.guilds g USING (world_id, guild_id)
             WHERE ticket.world_id = $1 AND g.state = 'Active'
               AND ticket.state = 'Pending' AND ticket.expires_at > clock_timestamp()
               AND (($3 = 2 AND ticket.kind = 'Application'
                     AND EXISTS (
                          SELECT FROM tbg_origins.guild_members leader
                          WHERE leader.guild_id = g.guild_id AND leader.character_id = $2
                            AND leader.role = 'Leader'))
                    OR ($3 = 1 AND ticket.kind = 'Invitation' AND ticket.character_id = $2)
                    OR ($3 = 3 AND ticket.kind = 'Invitation'
                        AND EXISTS (
                             SELECT FROM tbg_origins.guild_members issuer
                             WHERE issuer.guild_id = g.guild_id AND issuer.character_id = $2
                               AND (issuer.role = 'Leader' OR
                                    (issuer.role = 'Officer' AND ticket.issued_by = $2)))))
             ORDER BY ticket.created_at, ticket.ticket_id OFFSET $4 LIMIT $5",
            &[
                &scope.world,
                &scope.actor,
                &(audience as i32),
                &offset(page_number),
                &PAGE_LIMIT,
            ],
        )
        .await
        .map_err(statement_failure)?;
    let (more, rows) = page(rows);
    let mut reply = Reply::with_status(Status::Ok);
    reply.more = more;
    reply.tickets = rows
        .iter()
        .map(|row| TicketView {
            id: row.get("id"),
            clan: row.get("clan"),
            name: row.get("name"),
            tag: row.get("tag"),
            character: row.get("character_id"),
            expires: row.get("expires"),
            revision: row.get("revision"),
        })
        .collect();
    Ok(reply)
}

pub(super) async fn tags(
    tx: &Transaction<'_>,
    scope: Scope,
    characters: &[i64],
) -> Result<Reply, StorageError> {
    if characters.len() > MAX_TAG_LOOKUP || characters.iter().any(|id| *id <= 0) {
        return Ok(Reply::with_status(Status::Invalid));
    }
    let rows = tx
        .query(
            "SELECT m.character_id, g.tag
             FROM tbg_origins.guild_members m JOIN tbg_origins.guilds g USING (world_id, guild_id)
             WHERE m.world_id = $1 AND m.character_id = ANY($2) AND g.state = 'Active'
               AND g.tag IS NOT NULL",
            &[&scope.world, &characters],
        )
        .await
        .map_err(statement_failure)?;
    let mut reply = Reply::with_status(Status::Ok);
    reply.tags = rows
        .iter()
        .map(|row| TagView {
            character: row.get("character_id"),
            tag: row.get("tag"),
        })
        .collect();
    Ok(reply)
}

pub(super) async fn history(
    tx: &Transaction<'_>,
    scope: Scope,
    page_number: u16,
) -> Result<Reply, StorageError> {
    let rows = tx
        .query(
            "SELECT h.actor_id, h.target_id, h.action, extract(epoch FROM h.created_at)::bigint AS created_at
             FROM tbg_origins.guild_members actor
             JOIN tbg_origins.guilds g USING (world_id, guild_id)
             JOIN tbg_origins.guild_history h USING (world_id, guild_id)
             WHERE actor.world_id = $1 AND actor.character_id = $2 AND g.state = 'Active'
               AND actor.role IN ('Leader', 'Officer', 'Member')
             ORDER BY h.history_id DESC OFFSET $3 LIMIT $4",
            &[&scope.world, &scope.actor, &offset(page_number), &PAGE_LIMIT],
        )
        .await
        .map_err(statement_failure)?;
    let (more, rows) = page(rows);
    let mut reply = Reply::with_status(Status::Ok);
    reply.more = more;
    reply.history = rows
        .iter()
        .map(|row| HistoryView {
            actor: row.get("actor_id"),
            target: row.get("target_id"),
            action: row.get("action"),
            created_at: row.get("created_at"),
        })
        .collect();
    Ok(reply)
}

fn decode_public(row: &Row) -> PublicClan {
    PublicClan {
        id: row.get("id"),
        name: row.get("name"),
        tag: row.get("tag"),
        score: row.get("score"),
        member_limit: row.get("member_limit"),
        applications: row.get("applications_open"),
        revision: row.get("revision"),
    }
}

fn decode_clan(row: &Row) -> Result<Clan, StorageError> {
    Ok(Clan {
        public: decode_public(row),
        description: row.get("description"),
        emblem: row.get("emblem"),
        created_at: row.get("created_at"),
        founder: row.get("founder_id"),
        leader: row.get("leader_id"),
        role: role_on_wire(row.get("role"))?,
        experience: row.get("experience"),
    })
}
