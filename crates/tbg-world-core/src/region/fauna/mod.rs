//! Farm fauna runtime orchestration (ADR-0024, ADR-0025).

mod checkpoint;
mod colossal;
pub(in crate::region) use checkpoint::TerritoryImage;
mod combat;
mod navigation;
mod respawn;
mod state;
mod steering;

pub(super) use combat::STRIKE_SHOWN_TICKS;
pub(super) use state::Territory;

use crate::Tick;
use crate::combat::after;

use super::RegionState;

impl RegionState {
    pub(super) fn advance_fauna(&mut self, tick: Tick) {
        for territory in 0..self.territories.len() {
            for slot in 0..self.territories[territory].members.len() {
                self.advance_member(territory, slot, tick);
            }
        }
    }

    fn advance_member(&mut self, territory: usize, slot: usize, tick: Tick) {
        let member = self.territories[territory].members[slot].clone();
        let Some(handle) = member.handle else {
            if member.respawn_at.is_some_and(|due| tick >= due) {
                self.respawn_member(territory, slot, tick);
            }
            return;
        };
        if let Some(remove_at) = member.remove_at {
            if tick >= remove_at {
                let _ = self.despawn(handle);
                let state = &mut self.territories[territory];
                let respawn = state.populations[member.population].respawn_ticks;
                let member = &mut state.members[slot];
                member.handle = None;
                member.remove_at = None;
                member.respawn_at = after(tick, respawn);
                // A respawn is a new individual; the old one leaves with its body.
                member.individual = None;
                member.effective = None;
            }
            return;
        }
        let Ok(pose) = self.entity(handle).map(|entity| entity.pose) else {
            self.territories[territory].members[slot].handle = None;
            return;
        };
        let next = self.plan_step(territory, slot, handle, pose, tick);
        if next.position != pose.position {
            self.spatial.update(handle, pose.position, next.position);
        }
        if let Ok(entity) = self.entity_mut(handle) {
            entity.pose = next;
        }
    }
}
