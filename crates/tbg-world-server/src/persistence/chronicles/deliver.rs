//! The durable delivery transaction (`ADR-0067` §4): open `deliver_item` objectives take stack
//! units from the bag and record the new counts in the same commit, before the client is told.
//! The stored count is authoritative, so a retry after an unknown outcome never takes twice.

use std::collections::BTreeMap;

use tbg_world_protocol::ChronicleResult;
use tokio_postgres::Client;

use super::rows::{counts_from, ensure_state, upsert_progress};
use super::{DeliverOutcome, DeliverRequest, enabled};
use crate::persistence::{StorageError, commit_failure, ground::goods, statement_failure};

fn refused(result: ChronicleResult) -> DeliverOutcome {
    DeliverOutcome {
        result,
        delivered: Vec::new(),
    }
}

pub(crate) async fn deliver(
    client: &mut Client,
    req: DeliverRequest,
) -> Result<DeliverOutcome, StorageError> {
    if !enabled(client).await? {
        return Ok(refused(ChronicleResult::Unavailable));
    }
    if req.lines.is_empty() {
        return Ok(refused(ChronicleResult::MissingItems));
    }
    let tx = client.transaction().await.map_err(statement_failure)?;
    ensure_state(&tx, req.character).await?;
    tx.execute(
        "SELECT 1 FROM tbg_origins.chronicle_state
         WHERE world_id = 1 AND character_id = $1 FOR UPDATE",
        &[&req.character],
    )
    .await
    .map_err(statement_failure)?;
    let mut items: Vec<&str> = req.lines.iter().map(|l| l.item.as_str()).collect();
    items.sort_unstable();
    items.dedup();
    let owned = goods::owned(&tx, req.character, &items).await?;
    let mut available: BTreeMap<&str, i64> = items.iter().copied().zip(owned).collect();
    // Quest -> the counts this transaction writes for its occurrence.
    let mut written: BTreeMap<&str, tbg_world_backend::quests::QuestProgress> = BTreeMap::new();
    let mut delivered = Vec::new();
    let mut takes: BTreeMap<&str, i32> = BTreeMap::new();
    for line in &req.lines {
        let occurrence =
            i32::try_from(line.progress.occurrence).map_err(|_| StorageError::Incompatible)?;
        let stored = tx
            .query_opt(
                "SELECT counts::text, status FROM tbg_origins.chronicle_progress
                 WHERE world_id = 1 AND character_id = $1 AND quest_id = $2 AND occurrence = $3
                 FOR UPDATE",
                &[&req.character, &line.progress.quest_id, &occurrence],
            )
            .await
            .map_err(statement_failure)?;
        if stored
            .as_ref()
            .is_some_and(|row| !matches!(row.get::<_, &str>(1), "active" | "ready"))
        {
            continue;
        }
        let progress = written
            .entry(line.progress.quest_id.as_str())
            .or_insert_with(|| line.progress.clone());
        let stored_count = stored
            .as_ref()
            .and_then(|row| counts_from(row.get(0)).get(&line.objective).copied())
            .unwrap_or(0);
        let base = progress.count(&line.objective).max(stored_count);
        let remaining = line.required.saturating_sub(base);
        let have = available
            .get_mut(line.item.as_str())
            .ok_or(StorageError::Incompatible)?;
        let take = i64::from(remaining).min(*have).max(0);
        if take == 0 {
            continue;
        }
        *have -= take;
        let take = u32::try_from(take).map_err(|_| StorageError::Incompatible)?;
        progress.counts.insert(line.objective.clone(), base + take);
        *takes.entry(line.item.as_str()).or_default() -= i32::try_from(take).unwrap_or(i32::MAX);
        delivered.push((
            line.progress.quest_id.clone(),
            line.objective.clone(),
            line.item.clone(),
            take,
            base + take,
        ));
    }
    if delivered.is_empty() {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(refused(ChronicleResult::MissingItems));
    }
    let changes: Vec<(&str, i32)> = takes.into_iter().collect();
    if !goods::apply(&tx, req.character, &changes).await? {
        tx.rollback().await.map_err(statement_failure)?;
        return Ok(refused(ChronicleResult::MissingItems));
    }
    for (quest, progress) in &written {
        if delivered.iter().any(|(q, ..)| q == quest) {
            upsert_progress(&tx, req.character, progress).await?;
        }
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(DeliverOutcome {
        result: ChronicleResult::Applied,
        delivered,
    })
}
