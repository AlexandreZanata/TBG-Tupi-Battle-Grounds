//! Hydration of one explorer's Chronicles on login and the write-behind flush of the dirty set
//! (`ADR-0067` §2, §8). The flush carries non-economic counters only: claims and deliveries
//! commit in their own transactions.

use std::collections::BTreeSet;

use tbg_world_backend::quests::{QuestProgress, QuestStatus};
use tokio_postgres::{Client, GenericClient};

use super::rows::{
    campaign_from, campaign_label, counts_from, ensure_state, status_from, trust_from,
    upsert_progress,
};
use super::{FlushBatch, StoredChronicles, enabled};
use crate::persistence::{StorageError, commit_failure, statement_failure};

fn unsigned(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

/// `None` when migration 1021 is not installed.
pub(crate) async fn load(
    db: &impl GenericClient,
    who: i64,
) -> Result<Option<StoredChronicles>, StorageError> {
    if !enabled(db).await? {
        return Ok(None);
    }
    ensure_state(db, who).await?;
    let state = db
        .query_one(
            "SELECT campaign, tracked_quest, trust::text, titles, charts, contract_seed,
                    daily_period, daily_paid, weekly_period, weekly_paid, revision
             FROM tbg_origins.chronicle_state
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let seed: Vec<u8> = state.get(5);
    let seed: [u8; 16] = seed.try_into().map_err(|_| StorageError::Incompatible)?;
    let period = |index: usize| u32::try_from(state.get::<_, i32>(index)).unwrap_or(0);
    let paid = |index: usize| u32::try_from(state.get::<_, i64>(index)).unwrap_or(u32::MAX);
    let rows = db
        .query(
            "SELECT quest_id, occurrence, quest_revision, status, counts::text,
                    accepted_at_ms, completed_at_ms, claimed_at_ms
             FROM tbg_origins.chronicle_progress
             WHERE world_id = 1 AND character_id = $1 AND status IN ('active', 'ready')
             ORDER BY quest_id
             LIMIT 64",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let mut open = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(status) = status_from(row.get(3)) else {
            continue;
        };
        open.push(QuestProgress {
            quest_id: row.get(0),
            occurrence: u32::try_from(row.get::<_, i32>(1)).unwrap_or(0),
            revision: u32::try_from(row.get::<_, i32>(2)).unwrap_or(1),
            status,
            counts: counts_from(row.get(4)),
            accepted_at_ms: unsigned(row.get(5)),
            completed_at_ms: row.get::<_, Option<i64>>(6).map(unsigned),
            claimed_at_ms: row.get::<_, Option<i64>>(7).map(unsigned),
        });
    }
    // One-time claims forever; contract claims only while their period can still matter.
    let claimed = db
        .query(
            "SELECT quest_id, occurrence FROM tbg_origins.chronicle_claims
             WHERE world_id = 1 AND character_id = $1
               AND (occurrence = 0 OR claimed_at > clock_timestamp() - interval '8 days')
             ORDER BY quest_id, occurrence
             LIMIT 4096",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .into_iter()
        .map(|row| {
            (
                row.get::<_, String>(0),
                u32::try_from(row.get::<_, i32>(1)).unwrap_or(0),
            )
        })
        .collect();
    let titles: Vec<String> = state.get(3);
    let charts: Vec<String> = state.get(4);
    Ok(Some(StoredChronicles {
        campaign: campaign_from(state.get(0)),
        tracked: state.get(1),
        trust: trust_from(state.get(2)),
        titles: titles.into_iter().collect::<BTreeSet<_>>(),
        charts: charts.into_iter().collect(),
        seed,
        daily: (period(6), paid(7)),
        weekly: (period(8), paid(9)),
        revision: unsigned(state.get(10)),
        open,
        claimed,
    }))
}

/// Writes the dirty occurrences and the journal metadata in one transaction. A claimed
/// occurrence is never rewritten (`upsert_progress`), so a late flush cannot reopen it.
pub(crate) async fn flush(client: &mut Client, batch: FlushBatch) -> Result<(), StorageError> {
    if !enabled(client).await? {
        return Ok(());
    }
    let tx = client.transaction().await.map_err(statement_failure)?;
    ensure_state(&tx, batch.character).await?;
    let revision = i64::try_from(batch.revision).unwrap_or(i64::MAX);
    tx.execute(
        "UPDATE tbg_origins.chronicle_state
         SET campaign = CASE WHEN campaign = 'started' THEN campaign ELSE $2 END,
             tracked_quest = $3,
             revision = GREATEST(revision, $4),
             updated_at = clock_timestamp()
         WHERE world_id = 1 AND character_id = $1",
        &[
            &batch.character,
            &campaign_label(batch.campaign),
            &batch.tracked,
            &revision,
        ],
    )
    .await
    .map_err(statement_failure)?;
    for progress in &batch.progress {
        // Claims are written by their own transaction only.
        if progress.status != QuestStatus::Claimed {
            upsert_progress(&tx, batch.character, progress).await?;
        }
    }
    tx.commit().await.map_err(commit_failure)
}
