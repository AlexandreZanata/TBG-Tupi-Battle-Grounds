//! One explorer's whole Chronicles state and the pure transitions on it (`ADR-0067` P-03).
//! No SQL, no clock: the server passes `now_ms` and persists the dirty set.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::content::{BackendCatalog, QuestCategory, QuestDef, RepeatPolicy};
use crate::ids::TimestampMs;

use super::contracts::Periods;
use super::event::{ChronicleEvent, norm};
use super::index::ChronicleIndex;
use super::progress::{QuestProgress, QuestStatus};
use super::reward::ClaimPlan;

/// Most quests one explorer may hold open at once.
pub const MAX_ACTIVE_QUESTS: usize = 24;
/// Notices kept for the client to show once each.
pub const MAX_NOTICES: usize = 8;

/// How the campaign was entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CampaignState {
    /// A new explorer whose first quest is accepted on admission.
    Pending,
    /// Begun.
    Started,
    /// An existing explorer: the campaign waits in the journal and at the NPCs.
    #[default]
    Optional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Accepted = 1,
    Progress = 2,
    StepDone = 3,
    Ready = 4,
    Claimed = 5,
    Abandoned = 6,
    Expired = 7,
    TrustUp = 8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub seq: u32,
    pub kind: NoticeKind,
    pub quest: String,
    pub data: u32,
}

/// A visible consequence of an event, in the order it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Progress {
        quest: String,
        objective: String,
        count: u32,
        required: u32,
    },
    StepAdvanced {
        quest: String,
        step: usize,
    },
    Ready {
        quest: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceptError {
    Unknown,
    Prepared,
    Locked,
    TrustTooLow,
    AlreadyActive,
    AlreadyDone,
    NotOffered,
    TooManyActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionError {
    Unknown,
    NotActive,
    NotReady,
    NotAbandonable,
}

#[derive(Debug, Clone, Default)]
pub struct CharacterQuests {
    pub active: BTreeMap<String, QuestProgress>,
    /// Claimed `(quest, occurrence)` pairs; the permanent record that blocks a second payout.
    pub done: BTreeSet<(String, u32)>,
    /// NPC id -> trust percent.
    pub trust: BTreeMap<String, u8>,
    pub titles: BTreeSet<String>,
    pub tracked: Option<String>,
    pub campaign: CampaignState,
    /// Bumped on every change a client could see.
    pub revision: u64,
    pub notice_seq: u32,
    pub notices: VecDeque<Notice>,
    dirty: BTreeSet<String>,
    meta_dirty: bool,
}

impl CharacterQuests {
    pub fn new(campaign: CampaignState) -> Self {
        Self {
            campaign,
            ..Self::default()
        }
    }

    /// Quest ids whose progress changed since the last [`take_dirty`](Self::take_dirty).
    pub fn take_dirty(&mut self) -> (Vec<String>, bool) {
        let ids = std::mem::take(&mut self.dirty).into_iter().collect();
        (ids, std::mem::take(&mut self.meta_dirty))
    }

    pub fn is_dirty(&self) -> bool {
        !self.dirty.is_empty() || self.meta_dirty
    }

    pub fn mark_dirty(&mut self, quest: &str) {
        self.dirty.insert(quest.to_string());
        self.revision += 1;
    }

    pub fn mark_meta_dirty(&mut self) {
        self.meta_dirty = true;
        self.revision += 1;
    }

    fn notice(&mut self, kind: NoticeKind, quest: &str, data: u32) {
        self.notice_seq += 1;
        if self.notices.len() == MAX_NOTICES {
            self.notices.pop_front();
        }
        self.notices.push_back(Notice {
            seq: self.notice_seq,
            kind,
            quest: quest.to_string(),
            data,
        });
    }

    pub fn trust_percent(&self, npc: &str) -> u8 {
        self.trust.get(npc).copied().unwrap_or(0)
    }

    pub fn is_claimed(&self, quest: &str, occurrence: u32) -> bool {
        self.done.contains(&(quest.to_string(), occurrence))
    }

    /// Whether the quest's prerequisites and trust gate are met (ignores state and offers).
    pub fn is_unlocked(&self, def: &QuestDef) -> bool {
        def.availability == crate::content::Availability::Live
            && def.requires.iter().all(|r| self.is_claimed(r, 0))
            && (def.requires_trust == 0
                || def
                    .giver
                    .as_deref()
                    .is_some_and(|g| self.trust_percent(g) >= def.requires_trust))
    }

    /// Whether a one-time quest could be offered now (contracts also need to be drawn).
    pub fn can_offer(&self, def: &QuestDef) -> bool {
        self.is_unlocked(def)
            && !self.active.contains_key(&def.id)
            && !(def.repeat == RepeatPolicy::Once && self.is_claimed(&def.id, 0))
    }

    /// Opens an occurrence. `offered` are the contracts drawn for the current periods.
    pub fn accept(
        &mut self,
        catalog: &BackendCatalog,
        quest_id: &str,
        periods: Periods,
        offered: &[String],
        now_ms: TimestampMs,
    ) -> Result<&QuestProgress, AcceptError> {
        let def = catalog.quests.get(quest_id).ok_or(AcceptError::Unknown)?;
        if def.availability != crate::content::Availability::Live {
            return Err(AcceptError::Prepared);
        }
        if self.active.contains_key(quest_id) {
            return Err(AcceptError::AlreadyActive);
        }
        let occurrence = periods.occurrence(def.repeat);
        if self.is_claimed(quest_id, occurrence) {
            return Err(AcceptError::AlreadyDone);
        }
        if def.is_contract() && !offered.iter().any(|o| o == quest_id) {
            return Err(AcceptError::NotOffered);
        }
        if !def.requires.iter().all(|r| self.is_claimed(r, 0)) {
            return Err(AcceptError::Locked);
        }
        if def.requires_trust > 0
            && !def
                .giver
                .as_deref()
                .is_some_and(|g| self.trust_percent(g) >= def.requires_trust)
        {
            return Err(AcceptError::TrustTooLow);
        }
        if self.active.len() >= MAX_ACTIVE_QUESTS {
            return Err(AcceptError::TooManyActive);
        }
        self.active.insert(
            quest_id.to_string(),
            QuestProgress::new(def, occurrence, now_ms),
        );
        if self.tracked.is_none() || def.category == QuestCategory::Main {
            self.tracked = Some(quest_id.to_string());
            self.mark_meta_dirty();
        }
        self.notice(NoticeKind::Accepted, quest_id, 0);
        self.mark_dirty(quest_id);
        Ok(&self.active[quest_id])
    }

    /// Advances every active quest an event reacts to, using the shared index.
    pub fn apply(
        &mut self,
        index: &ChronicleIndex,
        catalog: &BackendCatalog,
        event: &ChronicleEvent,
        now_ms: TimestampMs,
    ) -> Vec<Change> {
        self.apply_where(index, catalog, event, now_ms, |_| true)
    }

    /// [`apply`](Self::apply) restricted to the quests `only` accepts, e.g. the delivery the
    /// server just committed for one NPC, so another quest naming the same item never counts
    /// goods it did not receive.
    pub fn apply_where(
        &mut self,
        index: &ChronicleIndex,
        catalog: &BackendCatalog,
        event: &ChronicleEvent,
        now_ms: TimestampMs,
        only: impl Fn(&str) -> bool,
    ) -> Vec<Change> {
        let mut changes = Vec::new();
        if self.active.is_empty() {
            return changes;
        }
        for r in index.matching(event) {
            if !only(&r.quest) {
                continue;
            }
            let Some(progress) = self.active.get_mut(&*r.quest) else {
                continue;
            };
            let Some(def) = catalog.quests.get(&*r.quest) else {
                continue;
            };
            if progress.status != QuestStatus::Active || progress.step(def) != usize::from(r.step) {
                continue;
            }
            let Some(objective) = def
                .steps
                .get(usize::from(r.step))
                .and_then(|s| s.objectives.get(usize::from(r.objective)))
            else {
                continue;
            };
            if objective
                .region
                .as_deref()
                .is_some_and(|region| event.region.as_deref() != Some(norm(region).as_str()))
            {
                continue;
            }
            if objective
                .group
                .is_some_and(|rule| !event.group.satisfies(rule))
            {
                continue;
            }
            let before = progress.count(&objective.id);
            let after = before.saturating_add(event.qty).min(objective.count);
            if after == before {
                continue;
            }
            progress.counts.insert(objective.id.clone(), after);
            changes.push(Change::Progress {
                quest: def.id.clone(),
                objective: objective.id.clone(),
                count: after,
                required: objective.count,
            });
            let quest = def.id.clone();
            let step_complete = progress.step_done(&def.steps[usize::from(r.step)]);
            let next = progress.step(def);
            let mut ready = false;
            if step_complete && next >= def.steps.len() {
                progress.status = QuestStatus::Ready;
                progress.completed_at_ms = Some(now_ms);
                ready = true;
                changes.push(Change::Ready {
                    quest: quest.clone(),
                });
            } else if step_complete {
                changes.push(Change::StepAdvanced {
                    quest: quest.clone(),
                    step: next,
                });
            }
            self.mark_dirty(&quest);
            self.notice(
                if ready {
                    NoticeKind::Ready
                } else if step_complete {
                    NoticeKind::StepDone
                } else {
                    NoticeKind::Progress
                },
                &quest,
                after,
            );
        }
        changes
    }

    pub fn abandon(
        &mut self,
        catalog: &BackendCatalog,
        quest_id: &str,
    ) -> Result<QuestProgress, ActionError> {
        let def = catalog.quests.get(quest_id).ok_or(ActionError::Unknown)?;
        if !def.abandonable || def.is_contract() || def.category == QuestCategory::Main {
            return Err(ActionError::NotAbandonable);
        }
        let mut progress = self.active.remove(quest_id).ok_or(ActionError::NotActive)?;
        progress.status = QuestStatus::Abandoned;
        if self.tracked.as_deref() == Some(quest_id) {
            self.tracked = None;
            self.mark_meta_dirty();
        }
        self.notice(NoticeKind::Abandoned, quest_id, 0);
        self.mark_dirty(quest_id);
        Ok(progress)
    }

    /// Settles an expired contract occurrence of every period that has rolled over.
    pub fn expire(&mut self, catalog: &BackendCatalog, periods: Periods) -> Vec<String> {
        let stale: Vec<String> = self
            .active
            .values()
            .filter(|p| {
                catalog.quests.get(&p.quest_id).is_some_and(|d| {
                    d.is_contract() && p.occurrence != periods.occurrence(d.repeat)
                })
            })
            .map(|p| p.quest_id.clone())
            .collect();
        for id in &stale {
            self.active.remove(id);
            if self.tracked.as_deref() == Some(id.as_str()) {
                self.tracked = None;
                self.mark_meta_dirty();
            }
            self.notice(NoticeKind::Expired, id, 0);
            self.mark_dirty(id);
        }
        stale
    }

    /// Whether the occurrence may be claimed now.
    pub fn claimable(&self, quest_id: &str) -> Result<&QuestProgress, ActionError> {
        match self.active.get(quest_id) {
            Some(p) if p.status == QuestStatus::Ready => Ok(p),
            Some(_) => Err(ActionError::NotReady),
            None => Err(ActionError::NotActive),
        }
    }

    /// Records a settled claim. Call after the durable commit succeeded.
    pub fn finish_claim(&mut self, plan: &ClaimPlan, now_ms: TimestampMs) {
        if let Some(mut progress) = self.active.remove(&plan.quest_id) {
            progress.status = QuestStatus::Claimed;
            progress.claimed_at_ms = Some(now_ms);
        }
        self.done.insert((plan.quest_id.clone(), plan.occurrence));
        for (npc, _, percent) in &plan.trust {
            self.trust.insert(npc.clone(), *percent);
            self.notice(NoticeKind::TrustUp, &plan.quest_id, u32::from(*percent));
        }
        self.titles.extend(plan.titles.iter().cloned());
        if self.tracked.as_deref() == Some(plan.quest_id.as_str()) {
            self.tracked = None;
        }
        if self.campaign == CampaignState::Pending {
            self.campaign = CampaignState::Started;
        }
        self.notice(NoticeKind::Claimed, &plan.quest_id, plan.coins);
        self.mark_dirty(&plan.quest_id);
        self.mark_meta_dirty();
    }

    /// Re-derives every open occurrence against the live catalog after a content change.
    pub fn reconcile(&mut self, catalog: &BackendCatalog, now_ms: TimestampMs) {
        let ids: Vec<String> = self.active.keys().cloned().collect();
        for id in ids {
            match catalog.quests.get(&id) {
                Some(def) => {
                    if self
                        .active
                        .get_mut(&id)
                        .is_some_and(|p| p.reconcile(def, now_ms))
                    {
                        self.mark_dirty(&id);
                    }
                }
                // A retired quest cannot be finished: keep the record, stop tracking it.
                None => {
                    if self.tracked.as_deref() == Some(id.as_str()) {
                        self.tracked = None;
                        self.mark_meta_dirty();
                    }
                }
            }
        }
    }
}
