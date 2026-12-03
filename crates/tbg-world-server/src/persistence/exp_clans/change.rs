//! Serialize clan mutations and bind durable receipts to the authenticated actor.

use sha2::{Digest, Sha256};
use tbg_world_backend::{ids::Uuid128, social::GuildRole};
use tokio_postgres::Transaction;

use super::{
    create, members,
    model::{Change, Reply, Scope, Status, role_from_sql, uuid},
    query,
    tickets::{self, Ticket},
};
use crate::persistence::{StorageError, statement_failure};

pub(super) struct ClanLock {
    pub id: String,
    pub limit: i16,
    revision: i64,
    applications: bool,
    active: bool,
}

struct Mutation<'a> {
    scope: Scope,
    revision: i64,
    change: &'a Change,
    expected_clan: Option<String>,
    ticket: Option<Ticket>,
}

impl Mutation<'_> {
    fn target(&self) -> Option<i64> {
        self.change
            .target()
            .or(self.ticket.as_ref().map(|ticket| ticket.character))
    }
}

pub(super) async fn perform(
    tx: &Transaction<'_>,
    scope: Scope,
    operation: u64,
    revision: u64,
    expected_clan: Option<&str>,
    change: &Change,
) -> Result<Reply, StorageError> {
    let Ok(revision) = i64::try_from(revision) else {
        return Ok(Reply::with_status(Status::Invalid));
    };
    if operation == 0 || !valid_target(change) {
        return Ok(Reply::with_status(Status::Invalid));
    }

    let clan = expected_clan.and_then(uuid);
    if change.member_bound() != clan.is_some() || (expected_clan.is_some() && clan.is_none()) {
        return Ok(Reply::with_status(Status::Invalid));
    }

    let creation = matches!(change, Change::Create { .. });
    let preliminary = ticket_for(tx, scope.world, change).await?;
    let mut mutation = Mutation {
        scope,
        revision,
        change,
        expected_clan: clan,
        ticket: preliminary,
    };
    lock_characters(tx, scope, mutation.target()).await?;

    let receipt = Receipt::new(scope, operation, revision, expected_clan, change)?;
    let status = match receipt.find(tx).await? {
        Some(status) => status,
        None => {
            mutation.ticket = ticket_for(tx, scope.world, change).await?;
            let status = apply(tx, mutation, receipt.id).await?;
            receipt.store(tx, status).await?;
            status
        }
    };
    let mut reply = Reply::with_status(status);
    // Replay the outcome while resolving all visible clan data from the current membership.
    reply.clan = query::current(tx, scope).await?;
    if creation && let Some(wallet) = create::wallet_projection(tx, scope).await? {
        reply.balance = Some(wallet.balance);
        reply.wallet_revision = Some(wallet.revision);
    }
    Ok(reply)
}

fn valid_target(change: &Change) -> bool {
    change.target().is_none_or(|target| target > 0)
        && change.ticket().is_none_or(|ticket| uuid(ticket).is_some())
        && match change {
            Change::Apply { clan } => uuid(clan).is_some(),
            _ => true,
        }
}

async fn ticket_for(
    tx: &Transaction<'_>,
    world: i64,
    change: &Change,
) -> Result<Option<Ticket>, StorageError> {
    let Some(id) = change.ticket().and_then(uuid) else {
        return Ok(None);
    };
    tickets::load(tx, world, &id).await
}

async fn lock_characters(
    tx: &Transaction<'_>,
    scope: Scope,
    target: Option<i64>,
) -> Result<(), StorageError> {
    let target = target.unwrap_or(scope.actor);
    let mut ids = [scope.actor, target];
    ids.sort_unstable();
    let limit = if ids[0] == ids[1] { 1 } else { 2 };
    for id in &ids[..limit] {
        let key = format!("tbg-exp-clan-character:{}:{id}", scope.world);
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
            &[&key],
        )
        .await
        .map_err(statement_failure)?;
    }
    Ok(())
}

pub(super) async fn membership(
    tx: &Transaction<'_>,
    world: i64,
    character: i64,
) -> Result<Option<(String, GuildRole)>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT m.guild_id::text, m.role
             FROM tbg_origins.guild_members m JOIN tbg_origins.guilds g USING (world_id, guild_id)
             WHERE m.world_id = $1 AND m.character_id = $2 AND g.state = 'Active'",
            &[&world, &character],
        )
        .await
        .map_err(statement_failure)?;
    row.map(|row| Ok((row.get(0), role_from_sql(row.get(1))?)))
        .transpose()
}

pub(super) async fn member_count(tx: &Transaction<'_>, clan: &str) -> Result<i64, StorageError> {
    let count = tx
        .query_one(
            "SELECT count(*) FROM tbg_origins.guild_members WHERE guild_id = $1::text::uuid",
            &[&clan],
        )
        .await
        .map_err(statement_failure)?;
    Ok(count.get(0))
}

async fn lock_clan(
    tx: &Transaction<'_>,
    world: i64,
    id: &str,
) -> Result<Option<ClanLock>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT revision, member_limit, applications_open, state = 'Active'
             FROM tbg_origins.guilds WHERE world_id = $1 AND guild_id = $2::text::uuid
             FOR UPDATE",
            &[&world, &id],
        )
        .await
        .map_err(statement_failure)?;
    Ok(row.map(|row| ClanLock {
        id: id.to_owned(),
        revision: row.get(0),
        limit: row.get(1),
        applications: row.get(2),
        active: row.get(3),
    }))
}

async fn apply(
    tx: &Transaction<'_>,
    m: Mutation<'_>,
    operation: Uuid128,
) -> Result<Status, StorageError> {
    if matches!(m.change, Change::Create { .. }) {
        if m.revision != 0 {
            return Ok(Status::Invalid);
        }
        let (status, clan) = create::create(tx, m.scope, operation, m.change).await?;
        if let Some(clan) = clan {
            history(tx, &m, &clan).await?;
        }
        return Ok(status);
    }

    let actor = membership(tx, m.scope.world, m.scope.actor).await?;
    let id = match requested_clan(&m, actor.as_ref().map(|(id, _)| id.as_str())) {
        Ok(id) => id,
        Err(status) => return Ok(status),
    };
    let Some(clan) = lock_clan(tx, m.scope.world, &id).await? else {
        return Ok(Status::NotFound);
    };
    if !clan.active {
        return Ok(Status::Closed);
    }
    if clan.revision != m.revision {
        return Ok(Status::Stale);
    }

    let role = actor.filter(|(id, _)| *id == clan.id).map(|(_, role)| role);
    let outcome = apply_existing(tx, &m, &clan, role).await?;
    if outcome == Status::Ok {
        if changes_revision(m.change) {
            tx.execute(
                "UPDATE tbg_origins.guilds SET revision = revision + 1
                 WHERE guild_id = $1::text::uuid",
                &[&clan.id],
            )
            .await
            .map_err(statement_failure)?;
        }
        history(tx, &m, &clan.id).await?;
    }
    Ok(outcome)
}

fn requested_clan(m: &Mutation<'_>, actor_clan: Option<&str>) -> Result<String, Status> {
    let id = match m.change {
        Change::Apply { clan } => uuid(clan),
        Change::Accept { .. } | Change::Decline { .. } => m
            .ticket
            .as_ref()
            .filter(|ticket| ticket.character == m.scope.actor && ticket.kind == "Invitation")
            .map(|ticket| ticket.clan.clone()),
        _ if actor_clan == m.expected_clan.as_deref() => m.expected_clan.clone(),
        _ => return Err(Status::Forbidden),
    };
    id.ok_or(Status::NotFound)
}

async fn apply_existing(
    tx: &Transaction<'_>,
    m: &Mutation<'_>,
    clan: &ClanLock,
    role: Option<GuildRole>,
) -> Result<Status, StorageError> {
    match m.change {
        Change::Apply { .. } if clan.applications => {
            tickets::issue(tx, m.scope, clan, m.scope.actor, true).await
        }
        Change::Apply { .. } => Ok(Status::Closed),
        Change::Invite { target } if role.is_some_and(GuildRole::can_invite) => {
            tickets::issue(tx, m.scope, clan, *target, false).await
        }
        _ if m.change.ticket().is_some() => apply_ticket(tx, m, clan, role).await,
        _ => apply_member_change(tx, m, clan, role).await,
    }
}

fn changes_revision(change: &Change) -> bool {
    matches!(
        change,
        Change::Accept { .. }
            | Change::Approve { .. }
            | Change::Remove { .. }
            | Change::Transfer { .. }
            | Change::SetRole { .. }
            | Change::Settings { .. }
            | Change::Leave
            | Change::Dissolve
    )
}

async fn apply_ticket(
    tx: &Transaction<'_>,
    m: &Mutation<'_>,
    clan: &ClanLock,
    role: Option<GuildRole>,
) -> Result<Status, StorageError> {
    let Some(ticket) = m.ticket.as_ref().filter(|ticket| ticket.clan == clan.id) else {
        return Ok(Status::NotFound);
    };
    match m.change {
        Change::Accept { .. } => tickets::admit(tx, m.scope, clan, ticket).await,
        Change::Decline { .. } => tickets::transition(tx, ticket, "Declined").await,
        Change::Revoke { .. } if tickets::can_revoke(m.scope.actor, role, ticket) => {
            tickets::transition(tx, ticket, "Revoked").await
        }
        Change::Approve { .. }
            if role == Some(GuildRole::Leader) && ticket.kind == "Application" =>
        {
            tickets::admit(tx, m.scope, clan, ticket).await
        }
        Change::Reject { .. }
            if role == Some(GuildRole::Leader) && ticket.kind == "Application" =>
        {
            tickets::transition(tx, ticket, "Declined").await
        }
        _ => Ok(Status::Forbidden),
    }
}

async fn apply_member_change(
    tx: &Transaction<'_>,
    m: &Mutation<'_>,
    clan: &ClanLock,
    role: Option<GuildRole>,
) -> Result<Status, StorageError> {
    let Some(role) = role else {
        return Ok(Status::Forbidden);
    };
    match m.change {
        Change::Remove { target } if role.can_invite() => {
            members::remove(tx, m.scope, clan, role, *target).await
        }
        Change::Leave => members::leave(tx, m.scope, clan, role).await,
        _ if role == GuildRole::Leader => leader_change(tx, m, clan).await,
        _ => Ok(Status::Forbidden),
    }
}

async fn leader_change(
    tx: &Transaction<'_>,
    m: &Mutation<'_>,
    clan: &ClanLock,
) -> Result<Status, StorageError> {
    match m.change {
        Change::SetRole { target, role } => {
            members::set_role(tx, m.scope, clan, *target, role).await
        }
        Change::Transfer { target } => members::transfer(tx, m.scope, clan, *target).await,
        Change::Settings { .. } => create::settings(tx, m.scope, &clan.id, m.change).await,
        Change::Dissolve => members::dissolve(tx, m.scope, clan).await,
        _ => Ok(Status::Forbidden),
    }
}

async fn history(tx: &Transaction<'_>, m: &Mutation<'_>, clan: &str) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.guild_history (world_id, guild_id, actor_id, target_id, action)
         VALUES ($1, $2::text::uuid, $3, $4, $5)",
        &[
            &m.scope.world,
            &clan,
            &m.scope.actor,
            &m.target(),
            &m.change.label(),
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

struct Receipt {
    id: Uuid128,
    actor: String,
    fingerprint: [u8; 32],
}

impl Receipt {
    const KIND: &str = "preview_clan_change";

    fn new(
        scope: Scope,
        nonce: u64,
        revision: i64,
        clan: Option<&str>,
        change: &Change,
    ) -> Result<Self, StorageError> {
        let mut identity = Sha256::new();
        identity.update(b"TBG-EXP-CLAN-CHANGE-ID-V1");
        identity.update(scope.world.to_be_bytes());
        identity.update(scope.actor.to_be_bytes());
        identity.update(nonce.to_be_bytes());
        let digest = identity.finalize();
        let mut id = [0; 16];
        id.copy_from_slice(&digest[..16]);
        id[6] = (id[6] & 0x0f) | 0x50;
        id[8] = (id[8] & 0x3f) | 0x80;
        let payload = serde_json::to_vec(&(revision, clan, change))
            .map_err(|_| StorageError::Incompatible)?;
        Ok(Self {
            id: Uuid128(id),
            actor: format!("clan:{}:{}", scope.world, scope.actor),
            fingerprint: Sha256::digest(payload).into(),
        })
    }

    async fn find(&self, tx: &Transaction<'_>) -> Result<Option<Status>, StorageError> {
        let row = tx
            .query_opt(
                "SELECT actor_id, operation_kind, payload_sha256, response_json::text
                 FROM tbg_origins.operation_receipts WHERE operation_id = $1::text::uuid",
                &[&self.id.to_hyphenated()],
            )
            .await
            .map_err(statement_failure)?;
        let Some(row) = row else {
            return Ok(None);
        };
        if row.get::<_, &str>(0) != self.actor
            || row.get::<_, &str>(1) != Self::KIND
            || row.get::<_, &[u8]>(2) != self.fingerprint
        {
            return Ok(Some(Status::Conflict));
        }
        serde_json::from_str(row.get(3))
            .map(Some)
            .map_err(|_| StorageError::Incompatible)
    }

    async fn store(&self, tx: &Transaction<'_>, result: Status) -> Result<(), StorageError> {
        let response = serde_json::to_string(&result).map_err(|_| StorageError::Incompatible)?;
        let status = if result == Status::Ok {
            "Committed"
        } else {
            "Rejected"
        };
        tx.execute(
            "INSERT INTO tbg_origins.operation_receipts (
                operation_id, actor_id, operation_kind, payload_sha256, status, response_json
             ) VALUES ($1::text::uuid, $2, $3, $4, $5, $6::text::jsonb)",
            &[
                &self.id.to_hyphenated(),
                &self.actor,
                &Self::KIND,
                &&self.fingerprint[..],
                &status,
                &response,
            ],
        )
        .await
        .map_err(statement_failure)?;
        Ok(())
    }
}
