//! Server-event-driven six-type quest engine with idempotent reward settlement (`BE015`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{BackendCatalog, QuestObjectiveKind};
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, TimestampMs};
use crate::transactions::DomainEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestStatus {
    Active,
    Completed,
    RewardClaimed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestProgress {
    pub character_id: CharacterId,
    pub quest_id: String,
    pub status: QuestStatus,
    /// Objective index -> current progress count.
    pub counts: BTreeMap<usize, u32>,
    pub accepted_at_ms: TimestampMs,
    pub completed_at_ms: Option<TimestampMs>,
    pub reward_claimed_at_ms: Option<TimestampMs>,
}

/// Persistent quest tracker updated strictly from authoritative server domain events.
#[derive(Debug, Default, Clone)]
pub struct QuestStore {
    progress: BTreeMap<(CharacterId, String), QuestProgress>,
}

impl QuestStore {
    pub fn accept(
        &mut self,
        catalog: &BackendCatalog,
        character_id: CharacterId,
        character_level: u32,
        quest_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<&QuestProgress> {
        let def = catalog
            .quests
            .get(quest_id)
            .ok_or_else(|| BackendError::NotFound(format!("quest {quest_id}")))?;
        if character_level < def.min_level {
            return Err(BackendError::LevelTooLow {
                required: def.min_level,
                actual: character_level,
            });
        }
        let key = (character_id, quest_id.to_string());
        if self.progress.contains_key(&key) {
            return Err(BackendError::AlreadyExists(format!(
                "quest {quest_id} already accepted or completed"
            )));
        }
        let mut counts = BTreeMap::new();
        for idx in 0..def.objectives.len() {
            counts.insert(idx, 0);
        }
        self.progress.insert(
            key.clone(),
            QuestProgress {
                character_id,
                quest_id: quest_id.to_string(),
                status: QuestStatus::Active,
                counts,
                accepted_at_ms: now_ms,
                completed_at_ms: None,
                reward_claimed_at_ms: None,
            },
        );
        Ok(&self.progress[&key])
    }

    /// Advances active quests matching an authoritative server `DomainEvent`.
    pub fn apply_event(
        &mut self,
        catalog: &BackendCatalog,
        event: &DomainEvent,
        now_ms: TimestampMs,
    ) {
        let (char_id, kind, target, delta) = match event {
            DomainEvent::CreatureKilled {
                character_id,
                creature_id,
            } => (
                *character_id,
                QuestObjectiveKind::KillCreature,
                creature_id.as_str(),
                1,
            ),
            DomainEvent::ItemCollected {
                character_id,
                item_id,
                qty,
            } => (
                *character_id,
                QuestObjectiveKind::CollectItem,
                item_id.as_str(),
                *qty,
            ),
            DomainEvent::ItemDelivered {
                character_id,
                item_id,
                qty,
            } => (
                *character_id,
                QuestObjectiveKind::DeliverItem,
                item_id.as_str(),
                *qty,
            ),
            DomainEvent::RegionVisited {
                character_id,
                region_id,
            } => (
                *character_id,
                QuestObjectiveKind::VisitRegion,
                region_id.as_str(),
                1,
            ),
            DomainEvent::NpcInteracted {
                character_id,
                npc_id,
            } => (
                *character_id,
                QuestObjectiveKind::InteractWithNpc,
                npc_id.as_str(),
                1,
            ),
            DomainEvent::ItemCrafted {
                character_id,
                item_id,
                qty,
            } => (
                *character_id,
                QuestObjectiveKind::CraftItem,
                item_id.as_str(),
                *qty,
            ),
            _ => return,
        };

        for ((cid, qid), prog) in &mut self.progress {
            if *cid != char_id || prog.status != QuestStatus::Active {
                continue;
            }
            let Some(def) = catalog.quests.get(qid) else {
                continue;
            };
            let mut all_done = true;
            for (idx, obj) in def.objectives.iter().enumerate() {
                let count = prog.counts.entry(idx).or_insert(0);
                if obj.kind == kind && obj.target_id == target {
                    *count = count.saturating_add(delta).min(obj.required_count);
                }
                if *count < obj.required_count {
                    all_done = false;
                }
            }
            if all_done {
                prog.status = QuestStatus::Completed;
                prog.completed_at_ms = Some(now_ms);
            }
        }
    }

    pub fn get(&self, character_id: CharacterId, quest_id: &str) -> Option<&QuestProgress> {
        self.progress.get(&(character_id, quest_id.to_string()))
    }

    pub fn mark_claimed(
        &mut self,
        character_id: CharacterId,
        quest_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let prog = self
            .progress
            .get_mut(&(character_id, quest_id.to_string()))
            .ok_or_else(|| BackendError::NotFound(format!("quest {quest_id} not accepted")))?;
        match prog.status {
            QuestStatus::Completed => {
                prog.status = QuestStatus::RewardClaimed;
                prog.reward_claimed_at_ms = Some(now_ms);
                Ok(())
            }
            QuestStatus::RewardClaimed => Err(BackendError::InvalidState(format!(
                "quest {quest_id} reward already claimed"
            ))),
            QuestStatus::Active => Err(BackendError::InvalidState(format!(
                "quest {quest_id} objectives incomplete"
            ))),
        }
    }
}
