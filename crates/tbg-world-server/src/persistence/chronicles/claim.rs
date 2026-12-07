//! The one durable claim transaction (`ADR-0067` P-05, C-R01): the permanent claim row, the
//! `quest_rewards` mint, bag stacks, trust, titles, charts and the contract period cap commit
//! together or not at all. Idempotent on `(character, quest, occurrence)`.

use sha2::{Digest, Sha256};
use tbg_world_backend::{
    ids::Uuid128,
    monetary::TUPI_COINS,
    pg_store::monetary::{self, Coins},
    quests::QuestStatus,
};
use tbg_world_protocol::ChronicleResult;
use tokio_postgres::{Client, Transaction};

use super::rows::{campaign_label, ensure_state, upsert_progress};
use super::{ClaimOutcome, ClaimRequest, PeriodCap, enabled};
use crate::persistence::{
    StorageError, Wallet, commit_failure, ground::goods, statement_failure, uuid_text,
};

fn outcome(result: ChronicleResult) -> ClaimOutcome {
    ClaimOutcome {
        result,
        wallet: None,
    }
}

/// The mint's operation id: one per claim, so a retried transaction is recognised (`C016-I02`).
fn operation_id(who: i64, quest: &str, occurrence: u32) -> Result<Uuid128, StorageError> {
    let mut hash = Sha256::new();
    hash.update(format!("TBG-CHRONICLE-CLAIM:{who}:{quest}:{occurrence}"));
    let digest = hash.finalize();
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x50;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    Uuid128::parse_hyphenated(&uuid_text(u128::from_be_bytes(raw)))
        .map_err(|_| StorageError::Incompatible)
}

fn json_map<V: serde::Serialize>(pairs: impl IntoIterator<Item = (String, V)>) -> String {
    let map: std::collections::BTreeMap<String, V> = pairs.into_iter().collect();
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".into())
}

async fn mint(
    tx: &Transaction<'_>,
    req: &ClaimRequest,
) -> Result<Result<Option<Wallet>, ChronicleResult>, StorageError> {
    if req.coins == 0 {
        return Ok(Ok(None));
    }
    let policy = TUPI_COINS
        .as_ref()
        .map_err(|_| StorageError::Incompatible)?;
    let quest = &req.progress.quest_id;
    let occurrence = req.progress.occurrence;
    let event = format!("chronicle:{}:{quest}:{occurrence}", req.character);
    let amount = Coins::new(i64::from(req.coins)).map_err(|_| StorageError::RejectedOperation)?;
    let applied = monetary::mint(
        tx,
        policy,
        monetary::Operation {
            id: operation_id(req.character, quest, occurrence)?,
            kind: "quest_reward",
            world: 1,
        },
        &monetary::Issuance {
            source: "quest_rewards",
            beneficiary: req.character,
            amount,
            event_key: &event,
            content_revision: i64::from(req.catalog_revision),
            reason: quest,
            budget: None,
        },
    )
    .await;
    Ok(match applied {
        Ok(monetary::Outcome::Applied { after, .. }) => Ok(Some(Wallet {
            balance: u64::try_from(after.available).unwrap_or(0),
            revision: u64::try_from(after.revision).unwrap_or(1),
        })),
        // The claim row is the gate; a recognised mint without it is an inconsistency.
        Ok(monetary::Outcome::Replayed) => Err(ChronicleResult::AlreadyDone),
        Err(_) => Err(ChronicleResult::Unavailable),
    })
}

async fn record_state(tx: &Transaction<'_>, req: &ClaimRequest) -> Result<(), StorageError> {
    let trust = json_map(
        req.trust
            .iter()
            .map(|(npc, p)| (npc.clone(), u32::from(*p))),
    );
    let charts: Vec<String> = req.charts.iter().map(|c| c.region.clone()).collect();
    let (daily, weekly) = match req.cap {
        Some(PeriodCap::Daily(period)) => (Some(period), None),
        Some(PeriodCap::Weekly(period)) => (None, Some(period)),
        None => (None, None),
    };
    let coins = i64::from(req.coins);
    let to_i32 = |p: Option<u32>| p.map(|p| i32::try_from(p).unwrap_or(i32::MAX));
    tx.execute(
        "UPDATE tbg_origins.chronicle_state
         SET campaign = CASE WHEN campaign = 'started' THEN campaign ELSE $2 END,
             trust = trust || $3::text::jsonb,
             titles = ARRAY(SELECT DISTINCT t FROM unnest(titles || $4::text[]) AS t ORDER BY t),
             charts = ARRAY(SELECT DISTINCT c FROM unnest(charts || $5::text[]) AS c ORDER BY c),
             daily_paid = CASE WHEN $6::int IS NULL THEN daily_paid
                               WHEN daily_period = $6 THEN daily_paid + $8 ELSE $8 END,
             daily_period = COALESCE($6, daily_period),
             weekly_paid = CASE WHEN $7::int IS NULL THEN weekly_paid
                                WHEN weekly_period = $7 THEN weekly_paid + $8 ELSE $8 END,
             weekly_period = COALESCE($7, weekly_period),
             updated_at = clock_timestamp()
         WHERE world_id = 1 AND character_id = $1",
        &[
            &req.character,
            &campaign_label(req.campaign_after),
            &trust,
            &req.titles,
            &charts,
            &to_i32(daily),
            &to_i32(weekly),
            &coins,
        ],
    )
    .await
    .map_err(statement_failure)?;
    for chart in &req.charts {
        // The bought-chart flag of ADR-0064: a quest unlocks the same chart (`C-S04`).
        let bits = vec![0u8; tbg_world_core::DiscoveryGrid::byte_len(chart.cols, chart.rows)];
        tx.execute(
            "INSERT INTO tbg_origins.map_discovery
                 (world_id, character_id, region_id, cols, rows, visited_bits, charted)
             VALUES (1, $1, $2, $3, $4, $5, true)
             ON CONFLICT (world_id, character_id, region_id) DO UPDATE
             SET charted = true, updated_at = clock_timestamp()",
            &[
                &req.character,
                &i64::from(chart.region_id),
                &i32::from(chart.cols),
                &i32::from(chart.rows),
                &bits,
            ],
        )
        .await
        .map_err(statement_failure)?;
    }
    Ok(())
}

/// Settles one ready occurrence. A replay or a concurrent second claim finds the claim row
/// and pays nothing (`AlreadyDone`); a full bag rolls everything back (`InventoryFull`).
pub(crate) async fn claim(
    client: &mut Client,
    req: ClaimRequest,
) -> Result<ClaimOutcome, StorageError> {
    if !enabled(client).await? {
        return Ok(outcome(ChronicleResult::Unavailable));
    }
    let tx = client.transaction().await.map_err(statement_failure)?;
    ensure_state(&tx, req.character).await?;
    // Serialises every claim of the explorer behind one row lock.
    tx.execute(
        "SELECT 1 FROM tbg_origins.chronicle_state
         WHERE world_id = 1 AND character_id = $1 FOR UPDATE",
        &[&req.character],
    )
    .await
    .map_err(statement_failure)?;
    let occurrence =
        i32::try_from(req.progress.occurrence).map_err(|_| StorageError::Incompatible)?;
    let items = json_map(req.items.iter().map(|(item, qty)| (item.clone(), *qty)));
    let trust = json_map(
        req.trust
            .iter()
            .map(|(npc, p)| (npc.clone(), u32::from(*p))),
    );
    let charts: Vec<String> = req.charts.iter().map(|c| c.region.clone()).collect();
    let catalog = i32::try_from(req.catalog_revision.max(1)).unwrap_or(i32::MAX);
    let inserted = tx
        .execute(
            "INSERT INTO tbg_origins.chronicle_claims
                 (world_id, character_id, quest_id, occurrence, coins, coins_clipped, items,
                  trust, titles, charts, catalog_revision)
             VALUES (1, $1, $2, $3, $4, $5, $6::text::jsonb, $7::text::jsonb, $8, $9, $10)
             ON CONFLICT DO NOTHING",
            &[
                &req.character,
                &req.progress.quest_id,
                &occurrence,
                &i64::from(req.coins),
                &req.coins_clipped,
                &items,
                &trust,
                &req.titles,
                &charts,
                &catalog,
            ],
        )
        .await
        .map_err(statement_failure)?;
    if inserted != 1 {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(outcome(ChronicleResult::AlreadyDone));
    }
    let wallet = match mint(&tx, &req).await? {
        Ok(wallet) => wallet,
        Err(result) => {
            tx.rollback().await.map_err(statement_failure)?;
            return Ok(outcome(result));
        }
    };
    if !req.items.is_empty() {
        let mut changes: Vec<(&str, i32)> = Vec::with_capacity(req.items.len());
        for (item, qty) in &req.items {
            changes.push((
                item.as_str(),
                i32::try_from(*qty).map_err(|_| StorageError::Incompatible)?,
            ));
        }
        if !goods::apply(&tx, req.character, &changes).await? {
            // Nothing partial: the claim row and the mint roll back with the bag.
            tx.rollback().await.map_err(statement_failure)?;
            return Ok(outcome(ChronicleResult::InventoryFull));
        }
    }
    record_state(&tx, &req).await?;
    let mut settled = req.progress.clone();
    settled.status = QuestStatus::Claimed;
    settled.claimed_at_ms = Some(req.claimed_at_ms);
    upsert_progress(&tx, req.character, &settled).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(ClaimOutcome {
        result: ChronicleResult::Applied,
        wallet,
    })
}
