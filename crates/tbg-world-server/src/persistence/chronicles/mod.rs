//! PostgreSQL persistence for the Chronicles of the Frontier (`ADR-0067`, `C015`, `C016`,
//! `C020`): hydration on login, the write-behind flush of non-economic counters, and the two
//! economic transactions (claim, delivery) that commit before the client is told.

mod claim;
mod deliver;
mod load;
mod rows;

#[cfg(test)]
mod pg_test;

use std::collections::{BTreeMap, BTreeSet};

use tbg_world_backend::quests::{CampaignState, QuestProgress};
use tbg_world_protocol::ChronicleResult;
use tokio_postgres::GenericClient;

use super::{StorageError, Wallet, statement_failure};

pub(crate) use claim::claim;
pub(crate) use deliver::deliver;
pub(crate) use load::{flush, load};

/// Everything hydrated for one explorer on login.
#[derive(Clone, Debug)]
pub(crate) struct StoredChronicles {
    pub campaign: CampaignState,
    pub tracked: Option<String>,
    pub trust: BTreeMap<String, u8>,
    pub titles: BTreeSet<String>,
    pub charts: BTreeSet<String>,
    pub seed: [u8; 16],
    /// `(period, coins paid)` of the last daily and weekly contract claims.
    pub daily: (u32, u32),
    pub weekly: (u32, u32),
    pub revision: u64,
    /// Open occurrences (`active` or `ready`).
    pub open: Vec<QuestProgress>,
    /// Claimed one-time quests, and contract occurrences of the last days.
    pub claimed: Vec<(String, u32)>,
}

/// Non-economic counters and journal metadata written behind the tick (`ADR-0067` §2).
#[derive(Clone, Debug)]
pub(crate) struct FlushBatch {
    pub character: i64,
    pub campaign: CampaignState,
    pub tracked: Option<String>,
    pub revision: u64,
    /// Occurrences to upsert as they are now, including abandoned and expired ones.
    pub progress: Vec<QuestProgress>,
}

/// A survey chart a claim unlocks, sized like the region's discovery grid.
#[derive(Clone, Debug)]
pub(crate) struct ChartGrant {
    pub region: String,
    pub region_id: u16,
    pub cols: u16,
    pub rows: u16,
}

/// Which contract period cap a claim fills.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PeriodCap {
    Daily(u32),
    Weekly(u32),
}

/// One durable claim: the pure `ClaimPlan` plus what the transaction needs to write it.
#[derive(Clone, Debug)]
pub(crate) struct ClaimRequest {
    pub character: i64,
    pub progress: QuestProgress,
    pub coins: u32,
    pub coins_clipped: bool,
    pub items: Vec<(String, u32)>,
    /// `(npc, percent after)`.
    pub trust: Vec<(String, u8)>,
    pub titles: Vec<String>,
    pub charts: Vec<ChartGrant>,
    pub cap: Option<PeriodCap>,
    pub campaign_after: CampaignState,
    pub catalog_revision: u32,
    pub claimed_at_ms: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct ClaimOutcome {
    /// `Applied`, `AlreadyDone`, `InventoryFull` or `Unavailable`.
    pub result: ChronicleResult,
    pub wallet: Option<Wallet>,
}

/// One open delivery objective and the counts the runtime holds for its occurrence.
#[derive(Clone, Debug)]
pub(crate) struct DeliveryLine {
    pub progress: QuestProgress,
    pub objective: String,
    pub item: String,
    pub required: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct DeliverRequest {
    pub character: i64,
    pub lines: Vec<DeliveryLine>,
}

#[derive(Clone, Debug)]
pub(crate) struct DeliverOutcome {
    /// `Applied`, `MissingItems` or `Unavailable`.
    pub result: ChronicleResult,
    /// `(quest, objective, item, units handed over, objective count after)` as committed.
    pub delivered: Vec<(String, String, String, u32, u32)>,
}

/// Whether migration 1021 is installed; an older schema keeps the Chronicles unavailable.
pub(in crate::persistence) async fn enabled(db: &impl GenericClient) -> Result<bool, StorageError> {
    Ok(db
        .query_one(
            "SELECT to_regclass('tbg_origins.chronicle_claims') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// Records a brand-new explorer's campaign as pending (`ADR-0067` C-E01): the runtime accepts
/// the campaign's first quest on admission. A database without migration 1021 skips it.
pub(in crate::persistence) async fn open_campaign(
    tx: &tokio_postgres::Transaction<'_>,
    who: i64,
) -> Result<(), StorageError> {
    if !enabled(tx).await? {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO tbg_origins.chronicle_state (world_id, character_id, campaign)
         VALUES (1, $1, 'pending')
         ON CONFLICT (world_id, character_id) DO UPDATE SET campaign = 'pending'",
        &[&who],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}
