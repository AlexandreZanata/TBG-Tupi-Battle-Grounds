//! The explorer's journal as the authority last described it (`ADR-0067` §6, wire 1.33): full views
//! replace it, patches update it by the rules of `ChroniclesView`. The client never derives progress
//! or rewards; it only stores what the server sent and queues one-shot notices for display.

pub(in crate::game) mod query;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use bevy::prelude::*;
use tbg_world_protocol::{
    ChronicleCampaign, ChronicleNotice, ChronicleOfferRow, ChroniclePeriods, ChronicleResult,
    ChronicleStatus, ChroniclesView,
};

pub(in crate::game) use query::QuestState;

/// Notices kept for display at most; older ones are dropped (they were acknowledged anyway).
const NOTICE_QUEUE: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::game) struct ActiveQuest {
    pub quest: String,
    pub occurrence: u32,
    pub status: ChronicleStatus,
    /// Counts by objective in catalog order (steps, then objectives).
    pub counts: Vec<u16>,
}

/// What one applied view changed, so systems that only care about a part skip the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::game) struct Applied {
    pub markers: bool,
    pub tracked: bool,
    pub journal: bool,
    pub notices: usize,
}

#[derive(Resource, Debug)]
pub(in crate::game) struct Chronicles {
    /// A full view arrived since the connection opened.
    pub known: bool,
    /// Next revision a mutating intent must carry.
    pub revision: u64,
    pub result: ChronicleResult,
    pub campaign: ChronicleCampaign,
    pub tracked: Option<String>,
    pub active: Vec<ActiveQuest>,
    pub done: BTreeSet<String>,
    pub offers: Vec<ChronicleOfferRow>,
    pub trust: BTreeMap<String, u8>,
    pub titles: Vec<String>,
    /// NPC id to wire marker value; `0` is never stored.
    pub markers: BTreeMap<String, u8>,
    pub periods: ChroniclePeriods,
    /// Bumped whenever markers change: marker views repaint only then.
    pub markers_epoch: u32,
    /// Bumped whenever the tracked quest or its progress changes.
    pub tracked_epoch: u32,
    /// Bumped whenever anything the journal shows changes.
    pub journal_epoch: u32,
    /// New notices not yet shown as toasts.
    pub pending: VecDeque<ChronicleNotice>,
    /// Highest notice sequence seen; notices at or below it are not shown twice.
    pub last_seq: u32,
    /// The sequence to acknowledge, once the notices up to it were queued.
    pub ack_due: Option<u32>,
}

impl Default for Chronicles {
    fn default() -> Self {
        Self {
            known: false,
            revision: 1,
            result: ChronicleResult::Ready,
            campaign: ChronicleCampaign::Optional,
            tracked: None,
            active: Vec::new(),
            done: BTreeSet::new(),
            offers: Vec::new(),
            trust: BTreeMap::new(),
            titles: Vec::new(),
            markers: BTreeMap::new(),
            periods: ChroniclePeriods::default(),
            markers_epoch: 0,
            tracked_epoch: 0,
            journal_epoch: 0,
            pending: VecDeque::new(),
            last_seq: 0,
            ack_due: None,
        }
    }
}

impl Chronicles {
    /// Forget everything when a connection closes; the next session starts from its full view.
    pub(in crate::game) fn reset(&mut self) {
        let epochs = (
            self.markers_epoch.wrapping_add(1),
            self.tracked_epoch.wrapping_add(1),
            self.journal_epoch.wrapping_add(1),
        );
        *self = Self::default();
        (self.markers_epoch, self.tracked_epoch, self.journal_epoch) = epochs;
    }

    /// Apply one view in arrival order. A patch older than the journal is ignored; a full view
    /// always replaces it.
    pub(in crate::game) fn apply(&mut self, view: ChroniclesView) -> Applied {
        if !view.full && (!self.known || view.revision < self.revision) {
            return self.notices_only(view.notices);
        }
        let tracked_before = (self.tracked.clone(), self.tracked_row());
        let markers_before = self.markers.clone();
        self.revision = view.revision;
        self.result = view.result;
        self.campaign = view.campaign;
        self.tracked = view.tracked;
        self.periods = view.periods;
        self.offers = view.offers;
        if view.full {
            self.known = true;
            self.active.clear();
            self.done.clear();
            self.trust.clear();
            self.titles.clear();
            self.markers.clear();
        }
        for row in view.active {
            let quest = ActiveQuest {
                quest: row.quest,
                occurrence: row.occurrence,
                status: row.status,
                counts: row.counts,
            };
            match self.active.iter_mut().find(|q| q.quest == quest.quest) {
                Some(slot) => *slot = quest,
                None => self.active.push(quest),
            }
        }
        self.active.retain(|q| !view.closed.contains(&q.quest));
        self.done.extend(view.done);
        for title in view.titles {
            if !self.titles.contains(&title) {
                self.titles.push(title);
            }
        }
        for row in view.trust {
            self.trust.insert(row.npc, row.percent);
        }
        for row in view.markers {
            if row.marker == 0 {
                self.markers.remove(&row.npc);
            } else {
                self.markers.insert(row.npc, row.marker);
            }
        }
        let mut applied = self.notices_only(view.notices);
        applied.journal = true;
        self.journal_epoch = self.journal_epoch.wrapping_add(1);
        if self.markers != markers_before {
            applied.markers = true;
            self.markers_epoch = self.markers_epoch.wrapping_add(1);
        }
        if (self.tracked.clone(), self.tracked_row()) != tracked_before {
            applied.tracked = true;
            self.tracked_epoch = self.tracked_epoch.wrapping_add(1);
        }
        applied
    }

    /// Queue notices not seen before; the server repeats a notice until it is acknowledged.
    fn notices_only(&mut self, notices: Vec<ChronicleNotice>) -> Applied {
        let mut applied = Applied::default();
        for notice in notices {
            if notice.seq <= self.last_seq {
                continue;
            }
            self.last_seq = notice.seq;
            self.ack_due = Some(notice.seq);
            if self.pending.len() == NOTICE_QUEUE {
                self.pending.pop_front();
            }
            self.pending.push_back(notice);
            applied.notices += 1;
        }
        applied
    }

    fn tracked_row(&self) -> Option<ActiveQuest> {
        let id = self.tracked.as_deref()?;
        self.active.iter().find(|q| q.quest == id).cloned()
    }
}
