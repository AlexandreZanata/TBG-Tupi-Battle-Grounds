//! Durable seasonal occurrence reconciliation on the preview identity worker.

#[cfg(test)]
mod pg_test;
mod schedule;

use std::{path::PathBuf, sync::Arc};

use tbg_world_backend::{content::BackendCatalog, world_events::seasonal::SeasonalDefinition};
use tbg_world_protocol::{SeasonalEvent, SeasonalView};
use tokio_postgres::{Client, Transaction};

use super::{StorageError, commit_failure, statement_failure};

pub(crate) struct Occurrence {
    regions: Vec<String>,
    event: SeasonalEvent,
}

pub(crate) fn view(occurrences: &[Occurrence], region: &str) -> SeasonalView {
    let local = || {
        occurrences
            .iter()
            .filter(|o| o.regions.iter().any(|r| r == region))
    };
    SeasonalView {
        active: local()
            .find(|o| o.event.state == "Active")
            .map(|o| o.event.clone()),
        next: local()
            .find(|o| matches!(o.event.state.as_str(), "Scheduled" | "Preparing"))
            .map(|o| {
                let mut next = o.event.clone();
                next.description.clear();
                next.lighting = None;
                next.boss = None;
                next.decorations.clear();
                next
            }),
    }
}

pub(crate) struct Refresh {
    pub catalog: Arc<BackendCatalog>,
    pub root: Option<PathBuf>,
    pub verified: bool,
}

pub(crate) struct Refreshed {
    pub catalog: Arc<BackendCatalog>,
    pub occurrences: Vec<Occurrence>,
}

pub(super) async fn refresh(
    client: &mut Client,
    input: Refresh,
) -> Result<Refreshed, StorageError> {
    let catalog = match input.root {
        Some(root) => match load_published(client, root, &input.catalog).await? {
            Some(verified) => verified,
            None if input.verified => input.catalog,
            None => return Err(StorageError::Unavailable),
        },
        None if input.verified => input.catalog,
        None => return Err(StorageError::Unavailable),
    };
    let transaction = client.transaction().await.map_err(statement_failure)?;
    let revision = revision(&catalog)?;
    if let Some(seasons) = &catalog.seasons {
        for definition in seasons.events.iter().filter(|d| d.enabled) {
            let boss = pin_boss(definition, &catalog)?;
            schedule::materialize(&transaction, definition, revision, boss).await?;
        }
    }
    transaction
        .execute(
            "UPDATE tbg_origins.world_event_occurrences SET state='Cancelled'
         WHERE content_revision <> $1 AND state IN ('Scheduled','Preparing')",
            &[&revision],
        )
        .await
        .map_err(statement_failure)?;
    transition(&transaction).await?;
    queue_bosses(&transaction).await?;
    let result = read(&transaction).await?;
    transaction.commit().await.map_err(commit_failure)?;
    Ok(Refreshed {
        catalog,
        occurrences: result,
    })
}

async fn load_published(
    client: &Client,
    root: PathBuf,
    current: &Arc<BackendCatalog>,
) -> Result<Option<Arc<BackendCatalog>>, StorageError> {
    let row = client.query_opt(
        "SELECT revision,bundle_sha256 FROM tbg_origins.content_revisions WHERE status='Active'",
        &[],
    ).await.map_err(statement_failure)?;
    let Some(row) = row else { return Ok(None) };
    let revision: i32 = row.try_get(0).map_err(statement_failure)?;
    let digest: Vec<u8> = row.try_get(1).map_err(statement_failure)?;
    if i32::try_from(current.revision).ok() == Some(revision) && digest == current.bundle_sha256 {
        return Ok(Some(Arc::clone(current)));
    }
    let candidate =
        tokio::task::spawn_blocking(move || BackendCatalog::load_from_dir(&root.join("backend")))
            .await
            .map_err(|_| StorageError::Unavailable)?
            .ok();
    Ok(candidate
        .filter(|c| i32::try_from(c.revision).ok() == Some(revision) && digest == c.bundle_sha256)
        .map(Arc::new))
}

async fn transition(tx: &Transaction<'_>) -> Result<(), StorageError> {
    tx.batch_execute(
        "UPDATE tbg_origins.world_event_occurrences
         SET state = CASE
           WHEN ends_at <= now() AND state = 'Active' THEN 'Closing'
           WHEN ends_at <= now() THEN 'Completed'
           WHEN starts_at <= now() THEN 'Active'
           ELSE 'Preparing' END
         WHERE content_revision IS NOT NULL AND state IN ('Scheduled','Preparing','Active')
           AND (ends_at <= now() OR state = 'Scheduled' AND prepares_at <= now()
                OR state = 'Preparing' AND starts_at <= now());
         UPDATE tbg_origins.world_event_occurrences e SET state = 'Completed'
         WHERE e.state = 'Closing' AND NOT EXISTS (
           SELECT FROM tbg_origins.world_boss_encounters b
           WHERE (b.world_id, b.event_id, b.occurrence_id)
               = (e.world_id, e.event_id, e.occurrence_id)
             AND b.state IN ('Requested','Active','Settling')
         );",
    )
    .await
    .map_err(statement_failure)
}

async fn queue_bosses(tx: &Transaction<'_>) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.world_boss_encounters
             (world_id, region_id, boss_key, event_id, occurrence_id)
         SELECT e.world_id, r.region_id, e.seasonal_definition #>> '{world_boss,id}',
                e.event_id, e.occurrence_id
         FROM tbg_origins.world_event_occurrences e
         JOIN tbg_origins.regions r ON r.world_id = e.world_id
            AND r.region_content_id = e.seasonal_definition #>> '{world_boss,region}'
         WHERE e.state = 'Active' AND e.starts_at <= now() AND e.ends_at > now()
            AND e.boss_definition IS NOT NULL
         ORDER BY e.starts_at, e.event_id
         ON CONFLICT DO NOTHING",
        &[],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn read(tx: &Transaction<'_>) -> Result<Vec<Occurrence>, StorageError> {
    let rows = tx
        .query(
            "SELECT occurrence_id, content_revision, state, seasonal_definition::text,
            greatest(0, extract(epoch FROM starts_at - now()))::bigint,
            greatest(0, extract(epoch FROM ends_at - now()))::bigint
         FROM tbg_origins.world_event_occurrences
         WHERE world_id = 1 AND content_revision IS NOT NULL
            AND state IN ('Scheduled','Preparing','Active')
         ORDER BY starts_at, event_id, occurrence_id
         LIMIT 64",
            &[],
        )
        .await
        .map_err(statement_failure)?;
    rows.iter()
        .map(|row| {
            let definition: SeasonalDefinition =
                serde_json::from_str(row.try_get(3).map_err(statement_failure)?)
                    .map_err(|_| StorageError::Incompatible)?;
            let revision: i32 = row.try_get(1).map_err(statement_failure)?;
            let start: i64 = row.try_get(4).map_err(statement_failure)?;
            let end: i64 = row.try_get(5).map_err(statement_failure)?;
            Ok(Occurrence {
                regions: definition.affected_regions,
                event: SeasonalEvent {
                    id: definition.id,
                    name: definition.name,
                    description: definition.description,
                    occurrence: row.try_get(0).map_err(statement_failure)?,
                    revision: u64::try_from(revision).map_err(|_| StorageError::Incompatible)?,
                    state: row.try_get(2).map_err(statement_failure)?,
                    seconds_to_start: u32::try_from(start).unwrap_or(u32::MAX),
                    seconds_to_end: u32::try_from(end).unwrap_or(u32::MAX),
                    boss: definition.world_boss.map(|boss| boss.id),
                    lighting: definition
                        .visual_profile
                        .as_ref()
                        .map(|visual| visual.lighting_rgb),
                    decorations: definition
                        .visual_profile
                        .map_or_else(Vec::new, |visual| visual.decorations),
                },
            })
        })
        .collect()
}

pub(super) fn revision(catalog: &BackendCatalog) -> Result<i32, StorageError> {
    i32::try_from(catalog.revision).map_err(|_| StorageError::Incompatible)
}

pub(super) fn pin_boss(
    definition: &SeasonalDefinition,
    catalog: &BackendCatalog,
) -> Result<Option<String>, StorageError> {
    let Some(link) = &definition.world_boss else {
        return Ok(None);
    };
    let raw = catalog
        .world_bosses
        .get(&link.id)
        .ok_or(StorageError::Incompatible)?;
    let mut boss: super::exp_boss::catalog::Definition =
        serde_json::from_slice(raw).map_err(|_| StorageError::Incompatible)?;
    if !boss.valid() || boss.id != link.id || boss.region != link.region {
        return Err(StorageError::Incompatible);
    }
    boss.bundle_revision = Some(catalog.revision);
    serde_json::to_string(&boss)
        .map(Some)
        .map_err(|_| StorageError::Incompatible)
}
