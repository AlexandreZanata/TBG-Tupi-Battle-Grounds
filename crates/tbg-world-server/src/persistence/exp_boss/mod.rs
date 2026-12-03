//! Bounded boss checkpoint and settlement work for the existing PostgreSQL writer.

mod allocation;
pub(crate) mod catalog;
pub(crate) mod loot;
pub(super) mod settlement;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::SystemTime,
};
use tbg_world_core::{BossIdentity, BossPhase, BossSnapshot, CharacterId, RegionId};
use tokio_postgres::{Client, Row, Transaction};

use super::{
    StorageError, commit_failure,
    ground::{Spawn, rules::Hunting},
    statement_failure,
};
use catalog::Definition;

pub(crate) struct Request {
    pub checkpoints: Vec<Checkpoint>,
    pub players: Vec<i64>,
    pub rejections: Vec<(u64, bool)>,
    pub scouting: bool,
}

pub(crate) struct Checkpoint {
    pub region: RegionId,
    pub snapshot: BossSnapshot,
    pub definition: Definition,
    pub hunting: Arc<Hunting>,
    pub drops: Vec<Spawn>,
}

pub(crate) struct Reply {
    pub encounters: Vec<Encounter>,
    pub identities: BTreeMap<CharacterId, BossIdentity>,
    pub receipts: BTreeMap<CharacterId, Receipt>,
    pub active_revision: Option<catalog::Revision>,
    pub cancelled_admissions: BTreeSet<u64>,
}

pub(crate) struct Encounter {
    pub id: u64,
    pub region: RegionId,
    pub key: String,
    pub definition: Option<Definition>,
    pub snapshot: Option<BossSnapshot>,
    pub ends_at: Option<SystemTime>,
    pub cancel_requested: bool,
    pub event_revision: Option<u32>,
    pub admission_deadline: Option<SystemTime>,
}

pub(crate) struct Receipt {
    pub encounter: u64,
    pub region: RegionId,
    pub definition: Definition,
    pub damage: u32,
    pub eligible_damage: u32,
    pub coins: u64,
    pub rank: u16,
    pub wallet: crate::persistence::Wallet,
}

pub(crate) async fn perform(client: &mut Client, work: Request) -> Result<Reply, StorageError> {
    for &(id, cancelled) in &work.rejections {
        let state = if cancelled { "Cancelled" } else { "Failed" };
        client.execute("UPDATE tbg_origins.world_boss_encounters SET state=$2::text,completed_at=clock_timestamp()
                        WHERE encounter_id=$1 AND state IN ('Requested','Active')",
            &[&signed(id)?, &state]).await.map_err(statement_failure)?;
    }
    let mut cancelled_admissions = BTreeSet::new();
    for checkpoint in &work.checkpoints {
        if write_checkpoint(client, checkpoint).await? == WriteOutcome::CancelledAdmission {
            cancelled_admissions.insert(checkpoint.snapshot.encounter);
        }
    }
    settlement::iterate(client, None).await?;
    let encounters = if work.scouting {
        read_encounters(client).await?
    } else {
        Vec::new()
    };
    let identities = if work.scouting && !encounters.is_empty() {
        read_identities(client, &work.players).await?
    } else {
        BTreeMap::new()
    };
    let active_revision = if encounters
        .iter()
        .any(|encounter| encounter.definition.is_none())
    {
        active_revision(client).await?
    } else {
        None
    };
    let receipts = settlement::personal_receipts(client, &work.players).await?;
    Ok(Reply {
        encounters,
        identities,
        receipts,
        active_revision,
        cancelled_admissions,
    })
}

async fn active_revision(client: &Client) -> Result<Option<catalog::Revision>, StorageError> {
    client.query_opt("SELECT revision,bundle_sha256 FROM tbg_origins.content_revisions WHERE status='Active'", &[])
        .await.map_err(statement_failure)?.map(|row| {
            let number = row.get::<_, i32>(0).try_into().map_err(|_| StorageError::Incompatible)?;
            let sha256 = row.get::<_, &[u8]>(1).try_into().map_err(|_| StorageError::Incompatible)?;
            Ok(catalog::Revision { number, sha256 })
        }).transpose()
}

async fn read_encounters(client: &Client) -> Result<Vec<Encounter>, StorageError> {
    client.query(
        "SELECT b.encounter_id,b.region_id,b.boss_key,
                COALESCE(b.catalog_json,CASE WHEN b.state='Requested' AND e.state='Active'
                    AND clock_timestamp()>=e.starts_at AND clock_timestamp()<e.ends_at THEN e.boss_definition END)::text,
                b.snapshot_json::text,b.ends_at,
                b.cancel_requested OR (b.state='Requested' AND e.event_id IS NOT NULL
                    AND (e.state<>'Active' OR clock_timestamp()<e.starts_at OR clock_timestamp()>=e.ends_at)),
                CASE WHEN b.state='Requested' THEN e.content_revision END,
                CASE WHEN b.state='Requested' THEN e.ends_at END
         FROM tbg_origins.world_boss_encounters b
         LEFT JOIN tbg_origins.world_event_occurrences e USING(world_id,event_id,occurrence_id)
         WHERE b.state IN ('Requested','Active') ORDER BY b.encounter_id LIMIT 32",
        &[],
    ).await.map_err(statement_failure)?.iter().map(|row| {
        let id = read_positive(row, 0)?;
        let region = RegionId::new(read_positive(row, 1)?).ok_or(StorageError::Incompatible)?;
        let definition = read_json(row, 3)?;
        let snapshot = read_json(row, 4)?;
        let event_revision = row.get::<_, Option<i32>>(7).map(u32::try_from).transpose().map_err(|_| StorageError::Incompatible)?;
        Ok(Encounter { id, region, key: row.get(2), definition, snapshot, ends_at: row.get(5), cancel_requested: row.get(6), event_revision, admission_deadline: row.get(8) })
    }).collect()
}

fn read_json<T: serde::de::DeserializeOwned>(
    row: &Row,
    column: usize,
) -> Result<Option<T>, StorageError> {
    row.try_get::<_, Option<&str>>(column)
        .map_err(|_| StorageError::Incompatible)?
        .map(|json| serde_json::from_str(json).map_err(|_| StorageError::Incompatible))
        .transpose()
}

async fn read_identities(
    client: &Client,
    players: &[i64],
) -> Result<BTreeMap<CharacterId, BossIdentity>, StorageError> {
    client.query(
        "SELECT id,COALESCE(a.account_id,-p.character_id),g.guild_id::text
         FROM unnest($1::bigint[]) AS player(id)
         LEFT JOIN tbg_origins.account_characters a ON a.world_id=1 AND a.character_id=id
         LEFT JOIN tbg_origins.accounts b ON b.account_id=a.account_id
         LEFT JOIN tbg_origins.preview_accounts p ON p.character_id=id AND p.session_expires>clock_timestamp() AND NOT p.key_revoked
         LEFT JOIN tbg_origins.guild_members m ON m.world_id=1 AND m.character_id=id
         LEFT JOIN tbg_origins.guilds g ON g.world_id=m.world_id AND g.guild_id=m.guild_id AND g.state='Active'
         WHERE b.status='Active' OR (b.account_id IS NULL AND p.character_id IS NOT NULL)",
        &[&players],
    ).await.map_err(statement_failure)?.iter().map(|row| {
        let character = CharacterId::new(read_positive(row, 0)?).ok_or(StorageError::Incompatible)?;
        Ok((character, BossIdentity { account: row.get(1), clan: row.get(2) }))
    }).collect()
}

#[derive(PartialEq, Eq)]
enum WriteOutcome {
    Recorded,
    CancelledAdmission,
}

async fn write_checkpoint(
    client: &mut Client,
    job: &Checkpoint,
) -> Result<WriteOutcome, StorageError> {
    let current = &job.snapshot;
    let encounter = signed(current.encounter)?;
    if !current.valid() || !job.definition.valid() || current.rules != job.definition.rules {
        return Err(StorageError::RejectedOperation);
    }
    let tx = client.transaction().await.map_err(statement_failure)?;
    // Take the event lock first, matching the operator cancellation path.
    let parent = lock_parent_occurrence(&tx, encounter).await?;
    let row = tx
        .query_opt(
            "SELECT state,boss_key,region_id,cancel_requested,
                COALESCE((snapshot_json->>'elapsed_ticks')::integer,-1)
         FROM tbg_origins.world_boss_encounters WHERE encounter_id=$1 FOR UPDATE",
            &[&encounter],
        )
        .await
        .map_err(statement_failure)?
        .ok_or(StorageError::Conflict)?;
    let previous_state: &str = row.get(0);
    if !matches!(previous_state, "Requested" | "Active") {
        let outcome = if previous_state == "Cancelled" {
            WriteOutcome::CancelledAdmission
        } else {
            WriteOutcome::Recorded
        };
        tx.commit().await.map_err(commit_failure)?;
        return Ok(outcome);
    }
    if previous_state == "Requested"
        && (row.get::<_, bool>(3) || !parent_allows_admission(parent, &job.definition)?)
    {
        tx.execute("UPDATE tbg_origins.world_boss_encounters SET state='Cancelled',completed_at=clock_timestamp() WHERE encounter_id=$1", &[&encounter])
            .await.map_err(statement_failure)?;
        tx.commit().await.map_err(commit_failure)?;
        return Ok(WriteOutcome::CancelledAdmission);
    }
    if row.get::<_, &str>(1) != job.definition.id || read_positive(&row, 2)? != job.region.get() {
        return Err(StorageError::Conflict);
    }
    let elapsed =
        i32::try_from(current.elapsed_ticks).map_err(|_| StorageError::RejectedOperation)?;
    if row.get::<_, i32>(4) > elapsed {
        return Err(StorageError::Conflict);
    }
    let state = checkpoint_state(current.phase, row.get(3));
    write_contributions(&tx, encounter, current).await?;
    let authorized = if state == "Settling" {
        seal(&tx, job, encounter).await?
    } else {
        0
    };
    update_checkpoint(&tx, job, encounter, state, authorized).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(WriteOutcome::Recorded)
}

async fn lock_parent_occurrence(
    tx: &Transaction<'_>,
    encounter: i64,
) -> Result<Option<Row>, StorageError> {
    tx.query_opt(
        "SELECT e.state,e.starts_at,e.ends_at,e.content_revision,e.boss_definition::text
         FROM tbg_origins.world_boss_encounters b JOIN tbg_origins.world_event_occurrences e
             USING(world_id,event_id,occurrence_id)
         WHERE b.encounter_id=$1 AND b.state='Requested'
         FOR SHARE OF e",
        &[&encounter],
    )
    .await
    .map_err(statement_failure)
}

fn parent_allows_admission(
    parent: Option<Row>,
    definition: &Definition,
) -> Result<bool, StorageError> {
    let Some(parent) = parent else {
        return Ok(true);
    };
    let wall = SystemTime::now();
    let valid_window = parent.get::<_, &str>(0) == "Active"
        && parent.get::<_, SystemTime>(1) <= wall
        && wall < parent.get::<_, SystemTime>(2);
    let expected_revision = parent
        .get::<_, Option<i32>>(3)
        .and_then(|revision| u32::try_from(revision).ok());
    let expected: Option<Definition> = read_json(&parent, 4)?;
    Ok(valid_window
        && (expected_revision.is_none() || definition.bundle_revision == expected_revision)
        && expected.as_ref().is_none_or(|pin| pin == definition))
}

fn checkpoint_state(phase: BossPhase, cancelled: bool) -> &'static str {
    match phase {
        BossPhase::Defeated => "Settling",
        _ if cancelled => "Cancelled",
        BossPhase::Failed => "Failed",
        _ => "Active",
    }
}

async fn write_contributions(
    tx: &Transaction<'_>,
    encounter: i64,
    current: &BossSnapshot,
) -> Result<(), StorageError> {
    let mut accounts = Vec::new();
    let mut chars = Vec::new();
    let mut clans = Vec::new();
    let mut damage = Vec::new();
    let mut attacks = Vec::new();
    let mut first_ticks = Vec::new();
    let mut last_ticks = Vec::new();
    let mut eligible = Vec::new();
    for (&account, contribution) in &current.contributions {
        accounts.push(account);
        chars.push(signed(contribution.character.get())?);
        clans.push(contribution.clan.as_deref());
        damage.push(i64::from(contribution.damage));
        attacks.push(
            i32::try_from(contribution.attacks).map_err(|_| StorageError::RejectedOperation)?,
        );
        first_ticks.push(contribution.first_tick as i32);
        last_ticks.push(contribution.last_tick as i32);
        eligible.push(current.eligible(contribution));
    }
    tx.execute(
        "INSERT INTO tbg_origins.world_boss_contributions
            (encounter_id,account_key,character_id,clan_id,effective_damage,valid_attacks,first_tick,last_tick,eligible)
         SELECT $1,account_id,actor_id,clan::uuid,damage,attacks,first_tick,last_tick,eligible
         FROM unnest($2::bigint[],$3::bigint[],$4::text[],$5::bigint[],$6::int[],$7::int[],$8::int[],$9::bool[])
           AS delta(account_id,actor_id,clan,damage,attacks,first_tick,last_tick,eligible)
         ON CONFLICT (encounter_id,account_key) DO UPDATE SET effective_damage=excluded.effective_damage,
            valid_attacks=excluded.valid_attacks,last_tick=excluded.last_tick,eligible=excluded.eligible
         WHERE world_boss_contributions.character_id=excluded.character_id
           AND world_boss_contributions.effective_damage<=excluded.effective_damage",
        &[&encounter, &accounts, &chars, &clans, &damage, &attacks, &first_ticks, &last_ticks, &eligible],
    ).await.map_err(statement_failure)?;
    Ok(())
}

async fn seal(tx: &Transaction<'_>, job: &Checkpoint, encounter: i64) -> Result<i64, StorageError> {
    let plan = allocation::allocate(&job.snapshot, job.definition.reward.pool);
    let mut recipients = Vec::new();
    let mut amounts = Vec::new();
    let mut ranks = Vec::new();
    for allocation in plan {
        recipients.push(signed(allocation.character.get())?);
        amounts.push(signed(allocation.amount)?);
        ranks.push(allocation.rank as i16);
    }
    if recipients.len() < usize::from(job.snapshot.rules.minimum_participants)
        || amounts.iter().sum::<i64>() != signed(job.definition.reward.pool)?
    {
        return Err(StorageError::RejectedOperation);
    }
    tx.execute(
        "INSERT INTO tbg_origins.world_boss_rewards (encounter_id,character_id,amount,damage_rank)
         SELECT $1,actor_id,amount,rank FROM unnest($2::bigint[],$3::bigint[],$4::smallint[]) AS plan(actor_id,amount,rank)",
        &[&encounter, &recipients, &amounts, &ranks],
    ).await.map_err(statement_failure)?;
    for drop in &job.drops {
        super::ground::insert_scoped(
            tx,
            drop,
            &job.hunting,
            job.definition.ground_loot.lifetime_seconds,
            Some(encounter),
        )
        .await?;
    }
    signed(job.definition.reward.pool)
}

async fn update_checkpoint(
    tx: &Transaction<'_>,
    job: &Checkpoint,
    encounter: i64,
    state: &str,
    authorized: i64,
) -> Result<(), StorageError> {
    let snapshot = &job.snapshot;
    let encoded_catalog =
        serde_json::to_string(&job.definition).map_err(|_| StorageError::Incompatible)?;
    let encoded_snapshot =
        serde_json::to_string(snapshot).map_err(|_| StorageError::Incompatible)?;
    let total_damage = i64::from(snapshot.rules.max_health - snapshot.hp);
    let eligible_damage = i64::from(allocation::eligible_damage(snapshot));
    let encounter_seconds = snapshot
        .rules
        .encounter_ticks
        .div_ceil(tbg_world_core::TICKS_PER_SECOND) as i32;
    tx.execute(
        "UPDATE tbg_origins.world_boss_encounters SET state=$2::text,
            catalog_json=COALESCE(catalog_json,$3::text::jsonb),snapshot_json=$4::text::jsonb,
            started_at=COALESCE(started_at,clock_timestamp()),
            ends_at=COALESCE(ends_at,clock_timestamp()+make_interval(secs=>$5::int::double precision)),
            completed_at=CASE WHEN $2::text IN ('Failed','Cancelled') THEN clock_timestamp() END,
            total_damage=$6,eligible_damage=$7,authorized_coins=$8
         WHERE encounter_id=$1 AND (catalog_json IS NULL OR catalog_json=$3::text::jsonb)",
        &[&encounter, &state, &encoded_catalog, &encoded_snapshot, &encounter_seconds, &total_damage, &eligible_damage, &authorized],
    ).await.map_err(statement_failure).and_then(|affected| if affected == 1 { Ok(()) } else { Err(StorageError::Conflict) })
}

pub(super) fn signed(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::RejectedOperation)
}

pub(super) fn read_positive(row: &Row, index: usize) -> Result<u64, StorageError> {
    row.try_get::<_, i64>(index)
        .ok()
        .and_then(|value| u64::try_from(value).ok())
        .ok_or(StorageError::Incompatible)
}
