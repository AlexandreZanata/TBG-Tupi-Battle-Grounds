//! Scheduled world event occurrences, participation tracking, and restart-safe idempotent claims (`BE015`).

pub mod seasonal;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, TimestampMs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventOccurrenceState {
    Scheduled,
    Active,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldEventOccurrence {
    pub event_id: String,
    pub occurrence_id: u64,
    pub state: EventOccurrenceState,
    pub starts_at_ms: TimestampMs,
    pub ends_at_ms: TimestampMs,
    pub participation_points: BTreeMap<CharacterId, u32>,
    pub claimed_by: BTreeSet<CharacterId>,
}

/// Manages scheduled world event occurrences and restart-safe claim deduplication.
#[derive(Debug, Default, Clone)]
pub struct WorldEventStore {
    occurrences: BTreeMap<(String, u64), WorldEventOccurrence>,
}

impl WorldEventStore {
    pub fn schedule_or_start(
        &mut self,
        catalog: &BackendCatalog,
        event_id: &str,
        occurrence_id: u64,
        starts_at_ms: TimestampMs,
        now_ms: TimestampMs,
    ) -> BackendResult<&WorldEventOccurrence> {
        let def = catalog
            .events
            .get(event_id)
            .ok_or_else(|| BackendError::NotFound(format!("world event {event_id}")))?;
        if occurrence_id == 0 {
            return Err(BackendError::InvalidInput(
                "occurrence_id must be >= 1".into(),
            ));
        }
        let ends_at_ms = starts_at_ms.saturating_add(def.duration_seconds.saturating_mul(1_000));
        let state = if now_ms >= ends_at_ms {
            EventOccurrenceState::Ended
        } else if now_ms >= starts_at_ms {
            EventOccurrenceState::Active
        } else {
            EventOccurrenceState::Scheduled
        };
        let key = (event_id.to_string(), occurrence_id);
        // A known occurrence keeps its claims and points: scheduling it again
        // (a restart, a scheduler retry) must never reopen its rewards.
        if self.occurrences.contains_key(&key) {
            return Ok(&self.occurrences[&key]);
        }
        self.occurrences.insert(
            key.clone(),
            WorldEventOccurrence {
                event_id: event_id.to_string(),
                occurrence_id,
                state,
                starts_at_ms,
                ends_at_ms,
                participation_points: BTreeMap::new(),
                claimed_by: BTreeSet::new(),
            },
        );
        Ok(&self.occurrences[&key])
    }

    pub fn record_participation(
        &mut self,
        event_id: &str,
        occurrence_id: u64,
        character_id: CharacterId,
        points: u32,
        now_ms: TimestampMs,
    ) -> BackendResult<u32> {
        let occ = self
            .occurrences
            .get_mut(&(event_id.to_string(), occurrence_id))
            .ok_or_else(|| BackendError::NotFound("event occurrence not found".into()))?;
        refresh_state(occ, now_ms);
        if occ.state != EventOccurrenceState::Active {
            return Err(BackendError::InvalidState(format!(
                "event occurrence not active ({:?})",
                occ.state
            )));
        }
        let total = occ.participation_points.entry(character_id).or_insert(0);
        *total = total.saturating_add(points);
        Ok(*total)
    }

    pub fn validate_and_mark_claim(
        &mut self,
        catalog: &BackendCatalog,
        event_id: &str,
        occurrence_id: u64,
        character_id: CharacterId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let def = catalog
            .events
            .get(event_id)
            .ok_or_else(|| BackendError::NotFound(format!("world event {event_id}")))?;
        let occ = self
            .occurrences
            .get_mut(&(event_id.to_string(), occurrence_id))
            .ok_or_else(|| BackendError::NotFound("event occurrence not found".into()))?;
        refresh_state(occ, now_ms);
        let pts = occ
            .participation_points
            .get(&character_id)
            .copied()
            .unwrap_or(0);
        if pts < def.min_participation_points {
            return Err(BackendError::PermissionDenied(
                "insufficient world event participation".into(),
            ));
        }
        if !occ.claimed_by.insert(character_id) {
            return Err(BackendError::AlreadyExists(
                "world event reward already claimed for this occurrence".into(),
            ));
        }
        Ok(())
    }

    pub fn active_summary(&self, now_ms: TimestampMs) -> Vec<(String, u64, EventOccurrenceState)> {
        self.occurrences
            .values()
            .map(|o| {
                let mut cloned = o.clone();
                refresh_state(&mut cloned, now_ms);
                (cloned.event_id, cloned.occurrence_id, cloned.state)
            })
            .collect()
    }
}

fn refresh_state(occ: &mut WorldEventOccurrence, now_ms: TimestampMs) {
    if now_ms >= occ.ends_at_ms {
        occ.state = EventOccurrenceState::Ended;
    } else if now_ms >= occ.starts_at_ms {
        occ.state = EventOccurrenceState::Active;
    }
}
