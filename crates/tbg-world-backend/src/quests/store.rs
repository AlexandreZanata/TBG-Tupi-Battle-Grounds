//! In-memory per-character store the backend prototype engine drives (`BE015`). It wraps the same
//! [`CharacterQuests`] the live server owns, so there is one quest engine, not two.

use std::collections::BTreeMap;

use crate::content::{BackendCatalog, QuestObjectiveKind};
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, TimestampMs};
use crate::transactions::DomainEvent;

use super::character::{AcceptError, ActionError, CampaignState, CharacterQuests};
use super::contracts::Periods;
use super::event::ChronicleEvent;
use super::index::ChronicleIndex;
use super::progress::QuestProgress;
use super::reward::plan;

/// Per-character quest tracker updated strictly from authoritative server domain events.
#[derive(Debug, Default, Clone)]
pub struct QuestStore {
    characters: BTreeMap<CharacterId, CharacterQuests>,
    index: Option<([u8; 32], usize, ChronicleIndex)>,
}

fn translate(
    catalog: &BackendCatalog,
    event: &DomainEvent,
) -> Option<(CharacterId, Vec<ChronicleEvent>)> {
    use QuestObjectiveKind as K;
    Some(match event {
        DomainEvent::CreatureKilled {
            character_id,
            creature_id,
        } => {
            let mut out = vec![ChronicleEvent::new(K::KillCreature, creature_id, 1)];
            if catalog
                .creatures
                .get(creature_id)
                .is_some_and(|c| c.is_mini_boss)
            {
                out.push(ChronicleEvent::new(K::KillAlpha, creature_id, 1));
            }
            (*character_id, out)
        }
        DomainEvent::ItemCollected {
            character_id,
            item_id,
            qty,
        } => (
            *character_id,
            vec![ChronicleEvent::new(K::CollectItem, item_id, *qty)],
        ),
        DomainEvent::ItemDelivered {
            character_id,
            item_id,
            qty,
        } => (
            *character_id,
            vec![ChronicleEvent::new(K::DeliverItem, item_id, *qty)],
        ),
        DomainEvent::RegionVisited {
            character_id,
            region_id,
        } => (
            *character_id,
            vec![ChronicleEvent::new(K::VisitRegion, region_id, 1)],
        ),
        DomainEvent::NpcInteracted {
            character_id,
            npc_id,
        } => (
            *character_id,
            vec![ChronicleEvent::new(K::InteractWithNpc, npc_id, 1)],
        ),
        DomainEvent::ItemCrafted {
            character_id,
            item_id,
            qty,
        } => (
            *character_id,
            vec![ChronicleEvent::new(K::CraftItem, item_id, *qty)],
        ),
        _ => return None,
    })
}

fn map_accept(error: AcceptError, quest_id: &str) -> BackendError {
    match error {
        AcceptError::Unknown => BackendError::NotFound(format!("quest {quest_id}")),
        AcceptError::AlreadyActive | AcceptError::AlreadyDone => {
            BackendError::AlreadyExists(format!("quest {quest_id} already accepted or completed"))
        }
        other => {
            BackendError::InvalidState(format!("quest {quest_id} cannot be accepted: {other:?}"))
        }
    }
}

impl QuestStore {
    /// Rebuilds the event index only when the catalog it was built from changed.
    fn ensure_index(&mut self, catalog: &BackendCatalog) {
        let stamp = (catalog.bundle_sha256, catalog.quests.len());
        if self
            .index
            .as_ref()
            .is_none_or(|(h, n, _)| (*h, *n) != stamp)
        {
            self.index = Some((stamp.0, stamp.1, ChronicleIndex::build(catalog)));
        }
    }

    fn state(&mut self, character_id: CharacterId) -> &mut CharacterQuests {
        self.characters
            .entry(character_id)
            .or_insert_with(|| CharacterQuests::new(CampaignState::Optional))
    }

    pub fn accept(
        &mut self,
        catalog: &BackendCatalog,
        character_id: CharacterId,
        _character_level: u32,
        quest_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<&QuestProgress> {
        let periods = Periods::at(now_ms / 1_000);
        // The prototype has no contract draw: every contract template is offered.
        let offered: Vec<String> = catalog
            .quests
            .values()
            .filter(|d| d.is_contract())
            .map(|d| d.id.clone())
            .collect();
        self.state(character_id)
            .accept(catalog, quest_id, periods, &offered, now_ms)
            .map_err(|e| map_accept(e, quest_id))
    }

    /// Advances active quests matching an authoritative server `DomainEvent`.
    pub fn apply_event(
        &mut self,
        catalog: &BackendCatalog,
        event: &DomainEvent,
        now_ms: TimestampMs,
    ) {
        let Some((character_id, events)) = translate(catalog, event) else {
            return;
        };
        self.ensure_index(catalog);
        // Disjoint borrows: the index is read in place for every event, never copied.
        let Self { characters, index } = self;
        let Some((_, _, index)) = index.as_ref() else {
            return;
        };
        let state = characters
            .entry(character_id)
            .or_insert_with(|| CharacterQuests::new(CampaignState::Optional));
        for e in &events {
            state.apply(index, catalog, e, now_ms);
        }
    }

    pub fn get(&self, character_id: CharacterId, quest_id: &str) -> Option<&QuestProgress> {
        self.characters.get(&character_id)?.active.get(quest_id)
    }

    pub fn character(&self, character_id: CharacterId) -> Option<&CharacterQuests> {
        self.characters.get(&character_id)
    }

    /// Settles a ready quest in memory and returns what it paid.
    pub fn mark_claimed(
        &mut self,
        catalog: &BackendCatalog,
        character_id: CharacterId,
        quest_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<super::reward::ClaimPlan> {
        let def = catalog
            .quests
            .get(quest_id)
            .ok_or_else(|| BackendError::NotFound(format!("quest {quest_id}")))?;
        let state = self.state(character_id);
        let occurrence = state
            .claimable(quest_id)
            .map(|p| p.occurrence)
            .map_err(|e| match e {
                ActionError::NotReady => {
                    BackendError::InvalidState(format!("quest {quest_id} objectives incomplete"))
                }
                _ => BackendError::NotFound(format!("quest {quest_id} not accepted")),
            })?;
        let claim = plan(
            catalog,
            def,
            occurrence,
            |npc| state.trust_percent(npc),
            |title| state.titles.contains(title),
            0,
        );
        state.finish_claim(&claim, now_ms);
        Ok(claim)
    }

    /// Whether the reward of the occurrence was already settled.
    pub fn is_claimed(&self, character_id: CharacterId, quest_id: &str) -> bool {
        self.characters
            .get(&character_id)
            .is_some_and(|c| c.is_claimed(quest_id, 0))
    }
}
