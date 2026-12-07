//! One explorer's progress through one quest occurrence (`ADR-0067` P-02). Counters are keyed by
//! objective id and the current step is derived from them, so a revised quest keeps its progress.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{ObjectiveDef, QuestDef, StepDef, StepMode};
use crate::ids::TimestampMs;

/// Persisted state of an occurrence. "Available" is derived and never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestStatus {
    /// Accepted and in progress.
    Active,
    /// Every objective met; the reward waits for the claim.
    Ready,
    /// The reward was settled.
    Claimed,
    /// Left by the explorer (side quests only).
    Abandoned,
    /// A contract whose period ended unfinished.
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestProgress {
    pub quest_id: String,
    /// `0` for a one-time quest; the server day or week id for a contract.
    pub occurrence: u32,
    /// The quest revision the counters were last reconciled with.
    pub revision: u32,
    pub status: QuestStatus,
    /// Objective id -> progress.
    pub counts: BTreeMap<String, u32>,
    pub accepted_at_ms: TimestampMs,
    pub completed_at_ms: Option<TimestampMs>,
    pub claimed_at_ms: Option<TimestampMs>,
}

impl QuestProgress {
    pub fn new(def: &QuestDef, occurrence: u32, now_ms: TimestampMs) -> Self {
        Self {
            quest_id: def.id.clone(),
            occurrence,
            revision: def.revision,
            status: QuestStatus::Active,
            counts: BTreeMap::new(),
            accepted_at_ms: now_ms,
            completed_at_ms: None,
            claimed_at_ms: None,
        }
    }

    pub fn count(&self, objective: &str) -> u32 {
        self.counts.get(objective).copied().unwrap_or(0)
    }

    pub fn objective_done(&self, objective: &ObjectiveDef) -> bool {
        self.count(&objective.id) >= objective.count
    }

    pub fn step_done(&self, step: &StepDef) -> bool {
        match step.mode {
            StepMode::All => step.objectives.iter().all(|o| self.objective_done(o)),
            StepMode::Any => step.objectives.iter().any(|o| self.objective_done(o)),
        }
    }

    /// The index of the first step not yet complete; `def.steps.len()` when all are.
    pub fn step(&self, def: &QuestDef) -> usize {
        def.steps
            .iter()
            .position(|s| !self.step_done(s))
            .unwrap_or(def.steps.len())
    }

    /// Re-derives the status after the definition changed: unknown counters are dropped, the
    /// rest clamped, and a quest whose objectives are all met becomes `Ready`. Never touches a
    /// settled occurrence, so editing text, prices or rewards cannot pay a quest twice.
    pub fn reconcile(&mut self, def: &QuestDef, now_ms: TimestampMs) -> bool {
        if matches!(
            self.status,
            QuestStatus::Claimed | QuestStatus::Abandoned | QuestStatus::Expired
        ) {
            return false;
        }
        let before = (self.counts.clone(), self.status, self.revision);
        let required: BTreeMap<&str, u32> = def
            .objectives()
            .map(|(_, o)| (o.id.as_str(), o.count))
            .collect();
        self.counts
            .retain(|id, _| required.contains_key(id.as_str()));
        for (id, count) in &mut self.counts {
            *count = (*count).min(required[id.as_str()]);
        }
        self.revision = def.revision;
        if self.step(def) >= def.steps.len() {
            if self.status == QuestStatus::Active {
                self.status = QuestStatus::Ready;
                self.completed_at_ms.get_or_insert(now_ms);
            }
        } else if self.status == QuestStatus::Ready {
            self.status = QuestStatus::Active;
            self.completed_at_ms = None;
        }
        (self.counts.clone(), self.status, self.revision) != before
    }
}
