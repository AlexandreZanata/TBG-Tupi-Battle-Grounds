//! Row codecs shared by the Chronicles statements: status and campaign labels, JSON count and
//! trust maps, and the one progress upsert every writer uses (`ADR-0067` P-02).

use std::collections::BTreeMap;

use tbg_world_backend::quests::{CampaignState, QuestProgress, QuestStatus};
use tokio_postgres::GenericClient;

use crate::persistence::{StorageError, statement_failure};

pub(super) fn status_label(status: QuestStatus) -> &'static str {
    match status {
        QuestStatus::Active => "active",
        QuestStatus::Ready => "ready",
        QuestStatus::Claimed => "claimed",
        QuestStatus::Abandoned => "abandoned",
        QuestStatus::Expired => "expired",
    }
}

pub(super) fn status_from(label: &str) -> Option<QuestStatus> {
    Some(match label {
        "active" => QuestStatus::Active,
        "ready" => QuestStatus::Ready,
        "claimed" => QuestStatus::Claimed,
        "abandoned" => QuestStatus::Abandoned,
        "expired" => QuestStatus::Expired,
        _ => return None,
    })
}

pub(super) fn campaign_label(campaign: CampaignState) -> &'static str {
    match campaign {
        CampaignState::Pending => "pending",
        CampaignState::Started => "started",
        CampaignState::Optional => "optional",
    }
}

pub(super) fn campaign_from(label: &str) -> CampaignState {
    match label {
        "pending" => CampaignState::Pending,
        "started" => CampaignState::Started,
        _ => CampaignState::Optional,
    }
}

pub(super) fn counts_json(counts: &BTreeMap<String, u32>) -> String {
    serde_json::to_string(counts).unwrap_or_else(|_| "{}".into())
}

pub(super) fn counts_from(text: &str) -> BTreeMap<String, u32> {
    serde_json::from_str(text).unwrap_or_default()
}

pub(super) fn trust_from(text: &str) -> BTreeMap<String, u8> {
    serde_json::from_str::<BTreeMap<String, u32>>(text)
        .unwrap_or_default()
        .into_iter()
        .map(|(npc, percent)| (npc, percent.min(100) as u8))
        .collect()
}

fn millis(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// Writes one occurrence as the runtime holds it. Never resurrects a claimed occurrence: the
/// claim transaction is the only writer of `claimed` (`C-R01`).
pub(super) async fn upsert_progress(
    db: &impl GenericClient,
    who: i64,
    progress: &QuestProgress,
) -> Result<(), StorageError> {
    let occurrence = i32::try_from(progress.occurrence).map_err(|_| StorageError::Incompatible)?;
    let revision =
        i32::try_from(progress.revision.max(1)).map_err(|_| StorageError::Incompatible)?;
    db.execute(
        "INSERT INTO tbg_origins.chronicle_progress AS p
             (world_id, character_id, quest_id, occurrence, quest_revision, status, counts,
              accepted_at_ms, completed_at_ms, claimed_at_ms)
         VALUES (1, $1, $2, $3, $4, $5, $6::text::jsonb, $7, $8, $9)
         ON CONFLICT (world_id, character_id, quest_id, occurrence) DO UPDATE
         SET quest_revision = excluded.quest_revision,
             status = CASE
                 WHEN p.accepted_at_ms = excluded.accepted_at_ms
                      AND p.status = 'ready' AND excluded.status = 'active'
                 THEN p.status ELSE excluded.status END,
             counts = CASE
                 WHEN p.accepted_at_ms = excluded.accepted_at_ms THEN (
                     SELECT coalesce(jsonb_object_agg(k, greatest(
                                coalesce((p.counts ->> k)::bigint, 0),
                                coalesce((excluded.counts ->> k)::bigint, 0))), '{}'::jsonb)
                     FROM (SELECT jsonb_object_keys(p.counts)
                           UNION SELECT jsonb_object_keys(excluded.counts)) AS keys(k))
                 ELSE excluded.counts END,
             accepted_at_ms = excluded.accepted_at_ms,
             completed_at_ms = CASE
                 WHEN p.accepted_at_ms = excluded.accepted_at_ms
                 THEN coalesce(p.completed_at_ms, excluded.completed_at_ms)
                 ELSE excluded.completed_at_ms END,
             claimed_at_ms = excluded.claimed_at_ms,
             updated_at = clock_timestamp()
         WHERE p.status <> 'claimed'",
        &[
            &who,
            &progress.quest_id,
            &occurrence,
            &revision,
            &status_label(progress.status),
            &counts_json(&progress.counts),
            &millis(progress.accepted_at_ms),
            &progress.completed_at_ms.map(millis),
            &progress.claimed_at_ms.map(millis),
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

/// Makes sure the explorer has a state row; a missing one means an existing explorer
/// (`C-E01`), whose campaign is optional. Returns nothing: callers lock or read it next.
pub(super) async fn ensure_state(db: &impl GenericClient, who: i64) -> Result<(), StorageError> {
    db.execute(
        "INSERT INTO tbg_origins.chronicle_state (world_id, character_id, campaign)
         VALUES (1, $1, 'optional') ON CONFLICT DO NOTHING",
        &[&who],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}
