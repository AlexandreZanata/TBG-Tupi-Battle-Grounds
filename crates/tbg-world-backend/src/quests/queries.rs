//! Read-only questions the server asks an explorer's open quests at authoritative sites: which
//! kills must leave a quest item (`ADR-0067` C-O05), which goods an NPC may receive (§4) and
//! which retroactive objectives a newly opened step reads from existing state.

use crate::content::{BackendCatalog, QuestObjectiveKind, RepeatPolicy};

use super::character::CharacterQuests;
use super::event::norm;
use super::progress::QuestStatus;

/// One open `deliver_item` objective of the current step and what it still needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub quest: String,
    pub objective: String,
    pub item: String,
    pub remaining: u32,
}

impl CharacterQuests {
    /// Objective items the explorer's kill of `creature` must leave on the ground, bounded by
    /// each open one-time `collect_item` objective's remaining count (`C-O05`). Only the current
    /// step counts (`C-O02`).
    pub fn guaranteed_drops(&self, catalog: &BackendCatalog, creature: &str) -> Vec<(String, u32)> {
        let creature = norm(creature);
        let mut out: Vec<(String, u32)> = Vec::new();
        for progress in self.active.values() {
            let Some(def) = catalog.quests.get(&progress.quest_id) else {
                continue;
            };
            if progress.status != QuestStatus::Active || def.repeat != RepeatPolicy::Once {
                continue;
            }
            let Some(step) = def.steps.get(progress.step(def)) else {
                continue;
            };
            for o in &step.objectives {
                let remaining = o.count.saturating_sub(progress.count(&o.id));
                if o.kind == QuestObjectiveKind::CollectItem
                    && remaining > 0
                    && o.guaranteed_drop_from
                        .as_deref()
                        .is_some_and(|from| norm(from) == creature)
                {
                    match out.iter_mut().find(|(item, _)| *item == o.target) {
                        Some((_, qty)) => *qty = (*qty).max(remaining),
                        None => out.push((o.target.clone(), remaining)),
                    }
                }
            }
        }
        out
    }

    /// Open `deliver_item` objectives of the current step whose quest hands in to `npc` (the
    /// turn-in NPC, or the giver when there is none).
    pub fn deliveries(&self, catalog: &BackendCatalog, npc: &str) -> Vec<Delivery> {
        let mut out = Vec::new();
        for progress in self.active.values() {
            let Some(def) = catalog.quests.get(&progress.quest_id) else {
                continue;
            };
            let hand_in = def.turn_in.as_deref().or(def.giver.as_deref());
            if progress.status != QuestStatus::Active || hand_in != Some(npc) {
                continue;
            }
            let Some(step) = def.steps.get(progress.step(def)) else {
                continue;
            };
            for o in &step.objectives {
                let remaining = o.count.saturating_sub(progress.count(&o.id));
                if o.kind == QuestObjectiveKind::DeliverItem && remaining > 0 {
                    out.push(Delivery {
                        quest: def.id.clone(),
                        objective: o.id.clone(),
                        item: o.target.clone(),
                        remaining,
                    });
                }
            }
        }
        out
    }

    /// `(kind, target)` of the unfinished retroactive objectives in the quest's current step.
    pub fn retroactive(
        &self,
        catalog: &BackendCatalog,
        quest: &str,
    ) -> Vec<(QuestObjectiveKind, String)> {
        let (Some(progress), Some(def)) = (self.active.get(quest), catalog.quests.get(quest))
        else {
            return Vec::new();
        };
        if progress.status != QuestStatus::Active {
            return Vec::new();
        }
        def.steps
            .get(progress.step(def))
            .map(|step| {
                step.objectives
                    .iter()
                    .filter(|o| o.retroactive && !progress.objective_done(o))
                    .map(|o| (o.kind, o.target.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Drops the notices the client showed, up to and including `seq`.
    pub fn ack(&mut self, seq: u32) -> bool {
        let before = self.notices.len();
        self.notices.retain(|n| n.seq > seq);
        before != self.notices.len()
    }
}
