//! Local privileged operations for preview seasonal occurrences and boss encounters.

use std::path::Path;

use tbg_world_backend::{content::BackendCatalog, ids::Uuid128};
use tokio_postgres::{Row, Transaction};

use super::{
    DatabaseConfig, DatabasePurpose, StorageError, commit_failure, exp_boss::settlement,
    exp_events, statement_failure,
};

pub const EXPANSION_USAGE: &str = "expansion-admin ACTOR_ID REASON <events | start-event ID SECONDS | end-event ID OCCURRENCE | cancel-event ID OCCURRENCE | bosses | spawn-boss ID REGION | boss ENCOUNTER | cancel-boss ENCOUNTER | retry-boss ENCOUNTER | clans | stock>";

pub async fn expansion_admin(
    config: &DatabaseConfig,
    root: &Path,
    actor: &str,
    reason: &str,
    arguments: &[&str],
) -> Result<String, StorageError> {
    if actor.is_empty()
        || actor.len() > 80
        || !(3..=256).contains(&reason.trim().len())
        || actor.chars().chain(reason.chars()).any(char::is_control)
    {
        return Err(StorageError::RejectedOperation);
    }
    let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
    let tx = client.transaction().await.map_err(statement_failure)?;
    let (action, message) = match arguments {
        ["events"] => ("", list(&tx, EVENTS, &[]).await?),
        ["bosses"] => ("", list(&tx, BOSSES, &[]).await?),
        ["clans"] => ("", list(&tx, CLANS, &[]).await?),
        ["stock"] => ("", list(&tx, STOCK, &[]).await?),
        ["boss", id] => ("", list(&tx, BOSS, &[&positive(id)?]).await?),
        ["start-event", id, seconds] => {
            let duration = i32::try_from(positive(seconds)?)
                .ok()
                .filter(|n| *n <= 86_400 * 30)
                .ok_or(StorageError::RejectedOperation)?;
            ("start-event", start(&tx, root, id, duration).await?)
        }
        [action @ ("end-event" | "cancel-event"), id, occurrence] => (
            *action,
            close(&tx, id, positive(occurrence)?, *action == "cancel-event").await?,
        ),
        ["spawn-boss", id, region] => ("spawn-boss", spawn(&tx, id, region).await?),
        ["retry-boss", id] => (
            "retry-boss",
            one(
                &tx,
                "SELECT json_build_object('encounter', encounter_id, 'state', state)::text
                FROM tbg_origins.world_boss_encounters WHERE encounter_id=$1
                AND state IN ('Settling','Completed')",
                &[&positive(id)?],
            )
            .await?,
        ),
        ["cancel-boss", id] => (
            "cancel-boss",
            one(&tx, CANCEL_BOSS, &[&positive(id)?]).await?,
        ),
        _ => return Err(StorageError::RejectedOperation),
    };
    if !action.is_empty() {
        let operation = Uuid128::random_v4().map_err(|_| StorageError::Unavailable)?;
        tx.execute(
            "INSERT INTO tbg_origins.admin_audit_logs
                (actor_id,actor_role,action,target_ref,reason,operation_id,before_json,after_json)
             VALUES ($1,'Admin',$2,'origins-expansion',$3,$4::text::uuid,'{}',$5::text::jsonb)",
            &[
                &actor,
                &action,
                &reason.trim(),
                &operation.to_hyphenated(),
                &message,
            ],
        )
        .await
        .map_err(statement_failure)?;
    }
    tx.commit().await.map_err(commit_failure)?;
    if let ["retry-boss", id] = arguments {
        let encounter = positive(id)?;
        settlement::iterate(&mut client, Some(encounter)).await?;
        let remaining: i64 = client
            .query_one(
                "SELECT count(*) FROM tbg_origins.world_boss_rewards
             WHERE encounter_id=$1 AND settled_at IS NULL",
                &[&encounter],
            )
            .await
            .map_err(statement_failure)?
            .try_get(0)
            .map_err(statement_failure)?;
        return Ok(serde_json::json!({"encounter":encounter,"pending":remaining}).to_string());
    }
    Ok(message)
}

async fn start(
    tx: &Transaction<'_>,
    root: &Path,
    id: &str,
    duration: i32,
) -> Result<String, StorageError> {
    let catalog = BackendCatalog::load_from_dir(&root.join("backend"))
        .map_err(|_| StorageError::Incompatible)?;
    let definition = catalog
        .seasons
        .as_ref()
        .and_then(|seasons| seasons.events.iter().find(|event| event.id == id))
        .ok_or(StorageError::RejectedOperation)?;
    let revision = exp_events::revision(&catalog)?;
    let active: bool = tx
        .query_one(
            "SELECT EXISTS (SELECT FROM tbg_origins.content_revisions
         WHERE status='Active' AND revision=$1 AND bundle_sha256=$2)",
            &[&revision, &catalog.bundle_sha256.as_slice()],
        )
        .await
        .map_err(statement_failure)?
        .try_get(0)
        .map_err(statement_failure)?;
    if !active {
        return Err(StorageError::Incompatible);
    }
    let boss = exp_events::pin_boss(definition, &catalog)?;
    let body = serde_json::to_string(definition).map_err(|_| StorageError::Incompatible)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 839175))",
        &[&id],
    )
    .await
    .map_err(statement_failure)?;
    one(tx,
        "WITH inserted AS (
             INSERT INTO tbg_origins.world_event_occurrences
                (world_id,event_id,occurrence_id,state,starts_at,ends_at,prepares_at,content_revision,seasonal_definition,boss_definition)
             SELECT 1,$1,(extract(epoch FROM now()) * 1000)::bigint,'Active',
                    now(),now()+make_interval(secs=>$2::integer),now(),$3,$4::text::jsonb,$5::text::jsonb
             WHERE NOT EXISTS (
                SELECT FROM tbg_origins.world_event_occurrences
                WHERE world_id=1 AND event_id=$1 AND state IN ('Active','Closing') AND ends_at > now()
             )
             RETURNING event_id,occurrence_id,state,content_revision
         ) SELECT row_to_json(inserted)::text FROM inserted",
        &[&id, &duration, &revision, &body, &boss],
    ).await
}

async fn close(
    tx: &Transaction<'_>,
    id: &str,
    occurrence: i64,
    cancel: bool,
) -> Result<String, StorageError> {
    let state = if cancel { "Cancelled" } else { "Closing" };
    let result = one(
        tx,
        "WITH updated AS (
             UPDATE tbg_origins.world_event_occurrences SET state=$3
             WHERE world_id=1 AND event_id=$1 AND occurrence_id=$2
                AND content_revision IS NOT NULL AND state IN ('Scheduled','Preparing','Active')
             RETURNING event_id,occurrence_id,state
         ) SELECT row_to_json(updated)::text FROM updated",
        &[&id, &occurrence, &state],
    )
    .await?;
    if cancel {
        tx.execute(
            "UPDATE tbg_origins.world_boss_encounters SET cancel_requested=true
            WHERE world_id=1 AND event_id=$1 AND occurrence_id=$2
                AND state IN ('Requested','Active')",
            &[&id, &occurrence],
        )
        .await
        .map_err(statement_failure)?;
    }
    Ok(result)
}

async fn spawn(tx: &Transaction<'_>, id: &str, region: &str) -> Result<String, StorageError> {
    if id.len() > 48
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(StorageError::RejectedOperation);
    }
    one(
        tx,
        "WITH inserted AS (
        INSERT INTO tbg_origins.world_boss_encounters (world_id,region_id,boss_key)
        SELECT 1,region_id,$1 FROM tbg_origins.regions WHERE world_id=1 AND region_content_id=$2
        ON CONFLICT DO NOTHING RETURNING encounter_id, region_id, boss_key, state
    ) SELECT row_to_json(inserted)::text FROM inserted",
        &[&id, &region],
    )
    .await
}

fn positive(value: &str) -> Result<i64, StorageError> {
    value
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or(StorageError::RejectedOperation)
}

type Argument<'a> = &'a (dyn tokio_postgres::types::ToSql + Sync);

fn text(row: &Row) -> Result<String, StorageError> {
    row.try_get(0).map_err(statement_failure)
}

async fn list(
    tx: &Transaction<'_>,
    sql: &str,
    args: &[Argument<'_>],
) -> Result<String, StorageError> {
    let rows = tx.query(sql, args).await.map_err(statement_failure)?;
    let values: Vec<String> = rows.iter().map(text).collect::<Result<_, _>>()?;
    Ok(format!("[{}]", values.join(",")))
}

async fn one(
    tx: &Transaction<'_>,
    sql: &str,
    args: &[Argument<'_>],
) -> Result<String, StorageError> {
    tx.query_opt(sql, args)
        .await
        .map_err(statement_failure)?
        .as_ref()
        .map(text)
        .transpose()?
        .ok_or(StorageError::RejectedOperation)
}

const EVENTS: &str = "SELECT row_to_json(s)::text FROM (
    SELECT event_id,occurrence_id,state,starts_at,ends_at,content_revision
    FROM tbg_origins.world_event_occurrences WHERE content_revision IS NOT NULL
    ORDER BY starts_at DESC LIMIT 32
) s";
const BOSSES: &str = "SELECT row_to_json(s)::text FROM (
    SELECT encounter_id,region_id,boss_key,event_id,occurrence_id,state
    FROM tbg_origins.world_boss_encounters ORDER BY encounter_id DESC LIMIT 32
) s";
const BOSS: &str = "SELECT json_build_object('encounter',to_jsonb(b),
    'contributions',(SELECT json_agg(c) FROM (
        SELECT * FROM tbg_origins.world_boss_contributions WHERE encounter_id=$1 LIMIT 100) c),
    'rewards',(SELECT json_agg(r) FROM (
        SELECT * FROM tbg_origins.world_boss_rewards WHERE encounter_id=$1 LIMIT 100) r)
    )::text FROM tbg_origins.world_boss_encounters b WHERE encounter_id=$1";
const CANCEL_BOSS: &str = "WITH updated AS (
    UPDATE tbg_origins.world_boss_encounters SET cancel_requested=true
    WHERE encounter_id=$1 AND state IN ('Requested','Active')
    RETURNING encounter_id,cancel_requested
) SELECT row_to_json(updated)::text FROM updated";
const CLANS: &str = "SELECT row_to_json(s)::text FROM (
    SELECT guild_id,name,leader_id FROM tbg_origins.guilds ORDER BY name LIMIT 32
) s";
const STOCK: &str = "SELECT row_to_json(s)::text FROM (
    SELECT * FROM tbg_origins.npc_shop_stock LIMIT 32
) s";
