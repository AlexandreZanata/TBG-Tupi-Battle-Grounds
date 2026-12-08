//! The field's guardians: only declared fighters stand on the sand, and nobody wakes up
//! on it (ADR-0070).

use super::super::RegionState;
use crate::{CharacterId, EntityHandle, Position, Tick};

impl RegionState {
    /// Explorers on the field who do not fight there (never cleared, or cleared while
    /// unable to fight) are walked back to the nearest preparation point, so a spectator can
    /// neither body-block a bout nor stand inside a fight it cannot answer.
    pub(super) fn escort_trespassers(&mut self, _tick: Tick) {
        let Some(arena) = self.definition.arena() else {
            return;
        };
        let field = arena.field();
        let mut handles = std::mem::take(&mut self.scratch_handles);
        handles.clear();
        handles.extend(self.characters.values().copied());
        let mut escorted: Vec<(EntityHandle, CharacterId, Position)> = Vec::new();
        for &handle in &handles {
            let Ok(entity) = self.entity(handle) else {
                continue;
            };
            let Ok(actor) = entity.character() else {
                continue;
            };
            if actor.arena.is_none() && field.contains(entity.pose.position) {
                let to = arena.nearest_preparation(entity.pose.position);
                escorted.push((handle, actor.id, to));
            }
        }
        self.scratch_handles = handles;
        for (handle, character, to) in escorted {
            if self.arena.clearances.remove(&character).is_some() {
                self.arena.touch();
            }
            self.place_at(handle, to);
        }
    }

    /// A stored location on the field is not a safe place to wake up: an explorer who logs
    /// in there starts at the nearest preparation point instead.
    pub(crate) fn arena_safe_arrival(&self, position: Position) -> Position {
        match self.definition.arena() {
            Some(arena) if arena.field().contains(position) => arena.nearest_preparation(position),
            _ => position,
        }
    }
}
