//! One explorer's resident Chronicles state (`ADR-0067` P-03): the hydrated `CharacterQuests`,
//! its contract seed and period caps, the single economic request in flight, the write-behind
//! flush and what the client was last sent, so pushes carry only changes.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use tbg_world_backend::content::{BackendCatalog, RepeatPolicy};
use tbg_world_backend::quests::{
    CampaignState, CharacterQuests, ClaimPlan, Periods, QuestProgress, draw_contracts,
};
use tbg_world_core::RegionId;
use tbg_world_protocol::ChronicleResult;
use tokio::sync::{OwnedSemaphorePermit, oneshot};
use tokio::time::Instant;

use crate::persistence::{
    StorageError,
    chronicles::{ClaimOutcome, DeliverOutcome, StoredChronicles},
};

pub(super) type Received<T> = oneshot::Receiver<Result<T, StorageError>>;

/// How long a finished quest keeps its green check over the NPC.
pub(super) const RECENT_FOR: Duration = Duration::from_secs(30);
/// Interface acknowledgements one explorer may report per second (`C-O04`).
pub(super) const UI_PER_SECOND: u8 = 4;

pub(super) enum Load {
    Idle,
    Loading(Received<Option<StoredChronicles>>),
    Ready,
    /// Migration 1021 is missing: every intent answers `Unavailable`.
    Unavailable,
}

/// The one economic request of this explorer in flight; its reply slot is held so the result
/// always reaches the client (`C016-I01`).
pub(super) enum Settling {
    Claim {
        rx: Received<ClaimOutcome>,
        plan: ClaimPlan,
        slot: OwnedSemaphorePermit,
    },
    Deliver {
        rx: Received<DeliverOutcome>,
        slot: OwnedSemaphorePermit,
    },
}

pub(crate) struct ResidentChronicles {
    pub(super) load: Load,
    pub(super) retry_at: Option<Instant>,
    pub(super) quests: CharacterQuests,
    pub(super) seed: [u8; 16],
    pub(super) daily: (u32, u32),
    pub(super) weekly: (u32, u32),
    pub(super) charts: BTreeSet<String>,
    pub(super) periods: Option<Periods>,
    /// The contracts drawn for the current day and week.
    pub(super) contracts: Vec<String>,
    pub(super) recent: VecDeque<(String, Instant)>,
    pub(super) settling: Option<Settling>,
    pub(super) flushing: Option<Received<()>>,
    /// Occurrences that left the open set (abandoned, expired) and still need a write.
    pub(super) settled: Vec<QuestProgress>,
    pub(super) last_flush: Instant,
    // What the client holds.
    pub(super) full_due: bool,
    pub(super) changed: BTreeSet<String>,
    pub(super) new_done: Vec<String>,
    pub(super) sent_markers: BTreeMap<String, u8>,
    pub(super) sent_trust: BTreeMap<String, u8>,
    pub(super) sent_titles: BTreeSet<String>,
    pub(super) sent_notice: u32,
    pub(super) sent_revision: u64,
    pub(super) last_push: Instant,
    pub(super) result: Option<(ChronicleResult, Option<u64>)>,
    // Sampling and rate limits.
    pub(super) ui_window: (Instant, u8),
    pub(super) last_region: Option<RegionId>,
    pub(super) pending_passage: Option<String>,
    /// The world event being channelled (`world_event` objectives name its kind).
    pub(crate) world_event: Option<&'static str>,
    /// Whether the caravan request in flight delivers a contract (`caravan_delivery`).
    pub(crate) caravan_delivery: bool,
    pub(super) last_spatial: Instant,
    pub(super) last_period_check: Instant,
}

impl Default for ResidentChronicles {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            load: Load::Idle,
            retry_at: None,
            quests: CharacterQuests::default(),
            seed: [0; 16],
            daily: (0, 0),
            weekly: (0, 0),
            charts: BTreeSet::new(),
            periods: None,
            contracts: Vec::new(),
            recent: VecDeque::new(),
            settling: None,
            flushing: None,
            settled: Vec::new(),
            last_flush: now,
            full_due: true,
            changed: BTreeSet::new(),
            new_done: Vec::new(),
            sent_markers: BTreeMap::new(),
            sent_trust: BTreeMap::new(),
            sent_titles: BTreeSet::new(),
            sent_notice: 0,
            sent_revision: 0,
            last_push: now,
            result: None,
            ui_window: (now, 0),
            last_region: None,
            pending_passage: None,
            world_event: None,
            caravan_delivery: false,
            last_spatial: now,
            last_period_check: now,
        }
    }
}

impl ResidentChronicles {
    /// Remembers the passage a transfer started from (`use_passage`, `ADR-0067`).
    pub(crate) fn note_passage(&mut self, passage: Option<String>) {
        self.pending_passage = passage;
    }

    pub(crate) fn ready(&self) -> bool {
        matches!(self.load, Load::Ready)
    }

    /// Nothing waits on PostgreSQL: the resident may retire (`ADR-0067` §2).
    pub(crate) fn settled(&self) -> bool {
        self.settling.is_none()
            && self.flushing.is_none()
            && self.settled.is_empty()
            && !(self.ready() && self.quests.is_dirty())
            && !matches!(self.load, Load::Loading(_))
    }

    /// A new session receives the whole journal on its first push.
    pub(crate) fn on_session_reattach(&mut self) {
        self.full_due = true;
    }

    /// Restores the persisted journal and re-derives it against the live catalog (P-02).
    pub(super) fn hydrate(
        &mut self,
        catalog: &BackendCatalog,
        stored: StoredChronicles,
        now_ms: u64,
    ) {
        let mut quests = CharacterQuests::new(stored.campaign);
        for progress in stored.open {
            quests.active.insert(progress.quest_id.clone(), progress);
        }
        quests.done = stored.claimed.into_iter().collect();
        quests.trust = stored.trust;
        quests.titles = stored.titles;
        quests.tracked = stored
            .tracked
            .filter(|t| quests.active.contains_key(t.as_str()));
        quests.revision = stored.revision;
        quests.reconcile(catalog, now_ms);
        self.quests = quests;
        self.seed = stored.seed;
        self.daily = stored.daily;
        self.weekly = stored.weekly;
        self.charts = stored.charts;
        self.load = Load::Ready;
        self.full_due = true;
    }

    /// Re-draws the contracts of `periods` (P-04); deterministic in the persisted seed.
    pub(super) fn redraw(&mut self, catalog: &BackendCatalog, periods: Periods) {
        let mut drawn = draw_contracts(
            catalog,
            &self.quests,
            &self.seed,
            periods,
            RepeatPolicy::Daily,
        );
        drawn.extend(draw_contracts(
            catalog,
            &self.quests,
            &self.seed,
            periods,
            RepeatPolicy::Weekly,
        ));
        self.contracts = drawn;
        self.periods = Some(periods);
    }

    /// Coins contracts already paid in the period of `repeat`.
    pub(super) fn paid(&self, repeat: RepeatPolicy) -> u32 {
        let Some(periods) = self.periods else {
            return 0;
        };
        match repeat {
            RepeatPolicy::Daily if self.daily.0 == periods.day => self.daily.1,
            RepeatPolicy::Weekly if self.weekly.0 == periods.week => self.weekly.1,
            _ => 0,
        }
    }

    pub(super) fn recently_done(&mut self, now: Instant) -> Vec<String> {
        while self
            .recent
            .front()
            .is_some_and(|(_, at)| now.saturating_duration_since(*at) >= RECENT_FOR)
        {
            self.recent.pop_front();
        }
        self.recent.iter().map(|(id, _)| id.clone()).collect()
    }

    /// Spends one interface acknowledgement from the per-second budget.
    pub(super) fn take_ui_budget(&mut self, now: Instant) -> bool {
        let (since, used) = &mut self.ui_window;
        if now.saturating_duration_since(*since) >= Duration::from_secs(1) {
            *since = now;
            *used = 0;
        }
        if *used >= UI_PER_SECOND {
            return false;
        }
        *used += 1;
        true
    }

    pub(super) fn campaign(&self) -> CampaignState {
        self.quests.campaign
    }
}
